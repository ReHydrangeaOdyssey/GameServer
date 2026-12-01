mod storage;
use storage::{io, persist};

use crate::{
    replay_record::{Record, unhex},
    rpc::Failure,
};
use ed25519_dalek::{SigningKey, VerifyingKey};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::{mpsc, oneshot};
const MAX_RECORD_BYTES: u64 = 4 * 1024 * 1024;
pub enum DurabilityFailure {
    Rejected(Failure),
    /// The same operation must be reconciled before advancing the runtime or retrying.
    Unknown(Failure),
}
#[derive(Clone, Copy)]
pub struct StorageLimits {
    pub max_bytes: u64,
    pub max_files: u64,
}
struct Work {
    record: Record,
    reply: oneshot::Sender<Result<Record, DurabilityFailure>>,
}
pub struct WalWriter {
    queue: mpsc::Sender<Work>,
}
impl WalWriter {
    pub fn start(
        root: PathBuf,
        key: SigningKey,
        capacity: usize,
        anchors: BTreeMap<u64, (u64, [u8; 32])>,
        limits: StorageLimits,
    ) -> Result<Self, crate::transport::Error> {
        if capacity == 0 {
            return Err("WAL queue capacity must be positive".into());
        }
        if limits.max_bytes == 0 || limits.max_files == 0 {
            return Err("WAL storage byte and file limits must be positive".into());
        }
        let (queue, mut receive) = mpsc::channel::<Work>(capacity);
        let key = Arc::new(key);
        tokio::spawn(async move {
            let mut anchors = anchors;
            let mut uncertain = BTreeSet::new();
            while let Some(work) = receive.recv().await {
                let battle = work.record.guild_battle_id;
                if uncertain.contains(&battle) {
                    let _closed = work
                        .reply
                        .send(Err(DurabilityFailure::Unknown(Failure::UNAVAILABLE)));
                    continue;
                }
                let result = write(&root, key.clone(), work.record, &mut anchors, limits).await;
                if matches!(&result, Err(DurabilityFailure::Unknown(_))) {
                    // Recovery must verify the on-disk chain before a writer is restarted.
                    uncertain.insert(battle);
                }
                let _closed = work.reply.send(result);
            }
        });
        Ok(Self { queue })
    }
    pub async fn append(&self, record: Record) -> Result<Record, DurabilityFailure> {
        let (reply, result) = oneshot::channel();
        self.queue
            .send(Work { record, reply })
            .await
            .map_err(|_| DurabilityFailure::Rejected(Failure::UNAVAILABLE))?;
        result
            .await
            .map_err(|_| DurabilityFailure::Unknown(Failure::UNAVAILABLE))?
    }
}

async fn write(
    root: &Path,
    key: Arc<SigningKey>,
    record: Record,
    anchors: &mut BTreeMap<u64, (u64, [u8; 32])>,
    limits: StorageLimits,
) -> Result<Record, DurabilityFailure> {
    let (last, previous) = anchors
        .get(&record.guild_battle_id)
        .copied()
        .unwrap_or((0, [0; 32]));
    let expected = last
        .checked_add(1)
        .ok_or(DurabilityFailure::Rejected(Failure::CONFLICT))?;
    let record = prepare_record(key, record, expected, previous)
        .await
        .map_err(DurabilityFailure::Rejected)?;
    let hash = unhex(&record.event_hash).map_err(DurabilityFailure::Rejected)?;
    // Once persistence starts, a failed acknowledgement does not prove absence on disk.
    persist(root, &record, limits)
        .await
        .map_err(DurabilityFailure::Unknown)?;
    anchors.insert(record.guild_battle_id, (record.event_index, hash));
    Ok(record)
}

async fn prepare_record(
    key: Arc<SigningKey>,
    mut record: Record,
    expected: u64,
    previous: [u8; 32],
) -> Result<Record, Failure> {
    tokio::task::spawn_blocking(move || {
        record.sign(&key)?;
        record.verify(&key.verifying_key(), expected, previous)?;
        Ok(record)
    })
    .await
    .map_err(|_| Failure::UNAVAILABLE)?
}
/// Verification only: recovery callers must also compare DB operations and replay-file contents before deletion.
pub async fn verify_directory(
    folder: &Path,
    instance: &str,
    battle: u64,
    keys: &BTreeMap<String, VerifyingKey>,
    anchor: (u64, [u8; 32]),
) -> Result<Vec<Record>, Failure> {
    let mut entries = tokio::fs::read_dir(folder).await.map_err(io)?;
    let mut records = BTreeMap::new();
    while let Some(entry) = entries.next_entry().await.map_err(io)? {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(Failure::CONFLICT);
        };
        if !name.starts_with("event_") || !name.ends_with(".json") {
            continue;
        }
        let metadata = entry.metadata().await.map_err(io)?;
        if entry.file_type().await.map_err(io)?.is_symlink()
            || !metadata.is_file()
            || metadata.len() > MAX_RECORD_BYTES
        {
            return Err(Failure::CONFLICT);
        }
        let bytes = tokio::fs::read(entry.path()).await.map_err(io)?;
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| Failure::CONFLICT)?;
        if record.instance_id != instance
            || record.guild_battle_id != battle
            || name != format!("event_{}_{}.json", record.event_index, record.operation_id)
        {
            return Err(Failure::CONFLICT);
        }
        if records.insert(record.event_index, record).is_some() {
            return Err(Failure::CONFLICT);
        }
    }
    let (mut index, mut previous) = anchor;
    for record in records.values() {
        index = index.checked_add(1).ok_or(Failure::CONFLICT)?;
        record.verify(
            keys.get(&record.signing_key_id).ok_or(Failure::CONFLICT)?,
            index,
            previous,
        )?;
        previous = unhex(&record.event_hash)?;
    }
    Ok(records.into_values().collect())
}

#[cfg(test)]
mod outcome_tests {
    use super::*;

    fn record() -> Record {
        Record {
            version: 2,
            record_kind: 0,
            instance_id: String::new(),
            signing_key_id: String::new(),
            guild_battle_id: 1,
            event_index: 1,
            operation_id: String::new(),
            envelope_wire: String::new(),
            prev_event_hash: String::new(),
            event_hash: String::new(),
            private_api_method: String::new(),
            private_request_wire: String::new(),
            record_hash: String::new(),
            signature: String::new(),
        }
    }

    #[tokio::test]
    async fn closed_queue_is_confirmed_rejection() {
        let (queue, receiver) = mpsc::channel(1);
        drop(receiver);
        let writer = WalWriter { queue };
        assert!(matches!(
            writer.append(record()).await,
            Err(DurabilityFailure::Rejected(_))
        ));
    }

    #[tokio::test]
    async fn lost_acknowledgement_is_unknown() {
        let (queue, mut receiver) = mpsc::channel::<Work>(1);
        let worker = tokio::spawn(async move {
            let accepted = receiver.recv().await.unwrap();
            drop(accepted.reply);
        });
        let writer = WalWriter { queue };
        assert!(matches!(
            writer.append(record()).await,
            Err(DurabilityFailure::Unknown(_))
        ));
        worker.await.unwrap();
    }
}
