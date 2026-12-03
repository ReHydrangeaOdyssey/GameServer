# 開発・検証

GameLogicを[git submodule](../.gitmodules)として参照します。ビルドにはgitlinkが指すcommitの取得が必要です。

リポジトリルートで次を実行します。未取得の依存がある場合、offline実行は失敗します。

```sh
cargo build --offline --locked
cargo clippy --offline --locked -- -D warnings
cargo fmt --check
```

起動設定は [src/startup/config.rs](../src/startup/config.rs) を参照してください。設定JSONのパスを第1引数として渡します。証明書・秘密鍵・認証情報をリポジトリへ保存しないでください。

今後の実装作業向けskill: [develop-game-server](../.agents/skills/develop-game-server/SKILL.md)。実装済みの範囲はソースと最新仕様を併せて確認してください。
