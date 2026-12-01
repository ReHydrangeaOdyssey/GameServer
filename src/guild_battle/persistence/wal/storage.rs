use super::{MAX_RECORD_BYTES, StorageLimits};
use crate::{replay_record::Record, rpc::Failure};
use std::path::Path;
use tokio::io::AsyncWriteExt;

pub(super) async fn persist(
    root: &Path,
    record: &Record,
    limits: StorageLimits,
) -> Result<(), Failure> {
    let metadata = tokio::fs::symlink_metadata(root).await.map_err(io)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(Failure::CONFLICT);
    }
    let folder = root.join(format!(
        "guild_battle_{}_{}",
        record.guild_battle_id, record.instance_id
    ));
    tokio::fs::create_dir_all(&folder).await.map_err(io)?;
    if tokio::fs::symlink_metadata(&folder)
        .await
        .map_err(io)?
        .file_type()
        .is_symlink()
    {
        return Err(Failure::CONFLICT);
    }
    // Durable directory operations are required; unsupported filesystems must fail closed.
    sync_directory(root).await?;
    let target = folder.join(format!(
        "event_{}_{}.json",
        record.event_index, record.operation_id
    ));
    let bytes = serde_json::to_vec(record).map_err(|_| Failure::BAD_REQUEST)?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(Failure::BAD_REQUEST);
    }
    if tokio::fs::try_exists(&target).await.map_err(io)? {
        if tokio::fs::metadata(&target).await.map_err(io)?.len() > MAX_RECORD_BYTES {
            return Err(Failure::CONFLICT);
        }
        if tokio::fs::symlink_metadata(&target)
            .await
            .map_err(io)?
            .file_type()
            .is_symlink()
        {
            return Err(Failure::CONFLICT);
        }
        let existing = tokio::fs::read(&target).await.map_err(io)?;
        if existing != bytes {
            return Err(Failure::CONFLICT);
        }
        tokio::fs::File::open(&target)
            .await
            .map_err(io)?
            .sync_all()
            .await
            .map_err(io)?;
        return sync_directory(&folder).await;
    }
    check_storage(root, bytes.len() as u64, limits).await?;
    let temporary = folder.join(format!(
        ".event_{}_{}.tmp",
        record.event_index,
        uuid::Uuid::new_v4()
    ));
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .await
        .map_err(io)?;
    file.write_all(&bytes).await.map_err(io)?;
    file.sync_all().await.map_err(io)?;
    drop(file);
    tokio::fs::rename(&temporary, &target).await.map_err(io)?;
    sync_directory(&folder).await
}

// The instance storage root must have one writer. Count unfinished temporary files too:
// failed persistence must never make quota usage disappear before recovery verifies it.
async fn check_storage(root: &Path, additional: u64, limits: StorageLimits) -> Result<(), Failure> {
    let mut pending = vec![root.to_path_buf()];
    let mut used_bytes = 0_u64;
    let mut used_files = 0_u64;
    while let Some(folder) = pending.pop() {
        let mut entries = tokio::fs::read_dir(folder).await.map_err(io)?;
        while let Some(entry) = entries.next_entry().await.map_err(io)? {
            let kind = entry.file_type().await.map_err(io)?;
            if kind.is_symlink() {
                return Err(Failure::CONFLICT);
            }
            if kind.is_dir() {
                pending.push(entry.path());
                continue;
            }
            if !kind.is_file() {
                return Err(Failure::CONFLICT);
            }
            let size = entry.metadata().await.map_err(io)?.len();
            used_bytes = used_bytes.checked_add(size).ok_or(Failure::UNAVAILABLE)?;
            used_files = used_files.checked_add(1).ok_or(Failure::UNAVAILABLE)?;
            if used_bytes > limits.max_bytes || used_files > limits.max_files {
                return Err(Failure::UNAVAILABLE);
            }
        }
    }
    // Projected usage = all existing files + this one immutable record (temp is renamed).
    if additional > limits.max_bytes.saturating_sub(used_bytes) || used_files == limits.max_files {
        return Err(Failure::UNAVAILABLE);
    }
    Ok(())
}
#[cfg(unix)]
async fn sync_directory(path: &Path) -> Result<(), Failure> {
    tokio::fs::File::open(path)
        .await
        .map_err(io)?
        .sync_all()
        .await
        .map_err(io)
}
#[cfg(not(unix))]
async fn sync_directory(_path: &Path) -> Result<(), Failure> {
    Err(Failure::UNAVAILABLE)
}
pub(super) fn io(_: std::io::Error) -> Failure {
    Failure::UNAVAILABLE
}
