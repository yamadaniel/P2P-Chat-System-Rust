# LynQ
P2Pを使用したチャットアプリ

## バージョン
Releaseを確認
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

## 現状の想定
PC-Aで登録 -> 中央サーバーに情報を送信

PC-BからユーザーIDを検索 -> 中央サーバーでの処理

PC-AとPC-Bでチャット -> P2P通信でサーバーを介さない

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


