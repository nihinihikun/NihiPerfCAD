# Contributing to NihiPerfCAD / NihiPerfCAD への貢献ガイド

NihiPerfCAD へのバグ報告・機能提案・部品/基板ライブラリの追加・翻訳改善の Pull Request を歓迎します．  
Bug reports, feature proposals, board/component library additions, and translation improvements are all welcome!

---

## 1. 翻訳の改善について / Translation Improvements

作者が直接検証できる言語は **日本語と英語のみ** です．  
The author only understands **Japanese and English**.

簡体字中国語 (`zh-CN`)・繁体字中国語 (`zh-TW`)・韓国語 (`ko`)・ドイツ語 (`de`)・フランス語 (`fr`)・スペイン語 (`es`) の UI 翻訳（`crates/nihiperfcad-core/src/i18n.rs`），ライブラリ翻訳（`[name_i18n]` / `[description_i18n]`），および `README.zh-CN.md` やユーザーマニュアルの改善 PR は特に歓迎しています．

---

## 2. 基板・部品ライブラリの追加 / Adding Boards or Components

1. 作り方は [library/HOW_TO_CREATE.md](library/HOW_TO_CREATE.md) を参照してください（`NihiPerfCAD-LibEditor` を使うと GUI で簡単に作成できます）．
2. 共有・配布する標準ライブラリは **英語ベース**（`name` / `category` / `description`）で記述し，可能であれば `[name_i18n]`（`ja`, `zh-CN` 等）を併記してください．
3. 以下のコマンドですべての単体テストおよびライブラリ整合性チェックが通ることを確認してください：
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

---

## 3. コード変更・バグ報告 / Code Changes & Bug Reports

- **バグ報告**: 発生手順・OS 環境・可能であれば `logs/nihiperfcad.log`（またはクラッシュログ）の該当箇所を Issue に添えてください．
- **Pull Request**:
  - 変更範囲を明確にし，コアロジックの変更には `crates/nihiperfcad-core/tests/` へ単体テストを追加してください．
  - Windows / macOS / Linux（x64 / ARM64）のいずれかの環境でビルド・全テストが通過し，OS 依存コード（ファイルパス・フォント・外部プロセス起動等）が他 OS のビルドを壊さないことを確認してください（GitHub Actions CI で自動検証されます）．
