# LynQ
P2Pを使用したチャットアプリ

## バージョン
Releaseを確認<br>
2026/10/22 初版リリース

## 使用言語
- Rust(Tauri)
- HTML
- CSS
- JavaScript

## 使用技術
- PostgreSQL
- iroh
- Docker

## 概要
チャットの際に中央サーバーを経由せずにP2P(Peer-to-Peer)で通信を行うシステム

中央サーバーは以下の際に利用される
- 新規登録
- ログイン
- ユーザー検索
- オンライン表示

それら以外で中央サーバーは使わない

## 目的
- P2P通信を利用した中央サーバーに依存しないサービスの作成
- メッセージ本文はサーバーに保存されず、中継される場合も暗号化されたまま
- 最悪の場合、中央サーバーがダウンしても検索をしたことのあるユーザーとはチャットを行うことはできる

## 主な機能
- ユーザー登録、ログイン（ログイン状態は再起動後も維持）
- ユーザーIDでの検索、オンライン表示
- 1対1のチャット（1通5000文字まで）
- 1人で複数の端末を使用可能（受信は全端末に届く）
- 履歴の保存（端末内のみ）
- 常駐、自動アップデート

## インストール
[Releases](https://github.com/yamadaniel/P2P-Chat-System-Rust/releases/latest)からダウンロード
- Windows: 'LynQ_x.x.x_x64-setup.exe'
- macOS (Apple Sillicon): 'LynQ_x.x.x_aarch64.dmg'

初回のみ手動で、以降は自動で更新される

## 構成
```mermaid
flowchart LR
    A[PC-A] <--> |メッセージ本文 P2P| B[PC-B]
    A --> |ログイン・検索| M[main<br>オンプレ]
    B --> |ログイン。検索| M
    A -.-> |mainの停止時| S[sub<br>クラウド]
    M --> |DBを複製| S
```

## 現在の制限
- 相手のアプリが起動していないと届かない
- 履歴は端末ごとに保存され、端末間で同期されない
- 履歴は暗号化せずに保存される
- mainの停止中は新規登録ができない

## 中央サーバーについて
中央サーバーにおいては1台にまとめると可用性や本番で落ちた場合に問題があるため2台構成にする。

オンプレ環境がmain、 クラウド環境をsubにすることで可用性、信頼性を向上させる。

subはmainのDBを複製する。それに伴いsubを読み取り専用にすることでDB統合の手間を省く。

## 備考
Windows11, macOS27 Golden Gateで検証済み

デバッグ時には
```shell
cargo tauri dev
```
で起動可能

## 参考文献
RustP2PChat<br>
https://github.com/cschladetsch/RustP2PChat

Rust と Web でつくる軽量デスクトップアプリ：Tauri 完全ガイド
https://qiita.com/automation2025/items/c2e5d77c08c37532a3a3

Rust製P2Pネットワーキングライブラリ「Iroh」を徹底解説する
https://zenn.dev/nonejp/articles/4f3fa837bcbb96


