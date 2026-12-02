# 実装状況

## 実装済みの機能・基盤

- HTTP/2・TLS 1.3・mTLSによる内部RPC、呼出元Roleの検証。
- Arena編成登録、対戦相手選択、GameLogicによる戦闘計算と初期Snapshot返却。
- Protobuf master読込・型変換、外部レアリティ供給用の仮実装境界。
- UFのみのCharacterでも元のSkill枠を保持してGameLogicへ渡す。Tactics消費TPの範囲外入力を変換時に拒否する。
- 加工済みSkillの必須段階が欠落・未指定なら、共有GameLogicの検証で拒否する。Protobuf変換境界のテストで確認する。
- 騎士団戦の容量管理、専用Worker、Ed25519署名付きWALと容量・件数制限。

## 未実装・未接続の機能と制限

騎士団戦のPreloadから開戦・戦闘・DB永続化までの接続は未完了です。Preloadは503を返し、受入可能状態にはしません。WALのDB／Replay File照合と復旧完了後の削除も未接続です。

仕様465afceで確定したDamage乱数写像はGameLogicへ接続済みです。毒強度の生成・再付与・保存と数値Skillコード対応が必要な未接続のArena計算は、GameLogicのエラーを503として返します。毒ダメージの2段階上限計算自体は実装済みです。

実装の変更時にこの一覧を更新してください。ここでいう実装済みは、実環境での結合検証完了を意味しません。
