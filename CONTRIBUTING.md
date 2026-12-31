# コントリビューションガイドライン / Contributing Guidelines

本プロジェクトへのバグ報告・機能提案・翻訳改善・Pull Request（PR）を歓迎します．  
開発の方向性のズレや作業の重複を防ぐため，**原則として PR を送る前に Issue を作成してください**．

> **English summary**: Bug reports, feature proposals, translation improvements, and Pull Requests are welcome. To avoid duplicated work or misaligned changes, **please open an Issue before submitting a Pull Request** (except for minor typo fixes or small obvious bug fixes), and link it with `Closes #<issue-number>`. To contribute third-party board or component libraries, please use the dedicated **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md)** repository.

---

## 1. PR を送る前のルール（Issue 先行）

- **機能追加・仕様変更・規模の大きい修正**:
  1. まず既存の Issue に同様の内容がないか確認してください．
  2. なければ新しく Issue を立て，課題・提案内容・変更方針を記載してください（バグ報告時は発生手順・OS 環境・可能であれば `logs/nihiperfcad.log` の該当箇所を添えてください）．
  3. 方針が固まってから PR を作成し，PR 本文に `Closes #<Issue番号>` を記載してください．
- **例外（Issue なしで直接 PR を送ってよいもの）**:
  - ドキュメントの誤字脱字（タイポ）修正やリンク切れ修正
  - 翻訳の改善（UI 翻訳 `crates/nihiperfcad-core/src/i18n.rs`，ライブラリの `[name_i18n]` / `[description_i18n]`，各言語 README 等）
  - 明白なコンパイルエラー・軽微なバグのピンポイント修正

---

## 2. 開発・PR 作成の手順

1. 本リポジトリを Fork し，`main` から作業用ブランチを作成してください（例: `fix/issue-12-wire-overlap` や `feat/add-shortcut`）．
2. 変更は 1 つの目的（1 Issue）につき 1 PR に絞ってください．
3. コアロジックを変更した場合は，可能な限り `crates/nihiperfcad-core/tests/` に単体テストを追加してください．
4. PR 作成前に，手元でフォーマット・静的解析・テストが通ることを確認してください（GitHub Actions CI でも Windows / macOS / Linux で自動検証されます）：
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md) の項目に沿って PR を作成してください．

---

## 3. ライブラリ追加について

- サードパーティ製の基板・部品ライブラリを投稿・共有する場合は，専用の **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library)** リポジトリ（[English](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/CONTRIBUTING.en.md) / [简体中文](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/CONTRIBUTING.zh-CN.md)）をご利用ください．GitHub Actions による自動審査・自動マージおよび個別 ZIP 配布に対応しています．
- 本体標準ライブラリへの追加・修正を提案したい場合は，まず Issue を立ててご相談ください．
- ライブラリ自体の作成方法は [library/HOW_TO_CREATE.md](library/HOW_TO_CREATE.md) を参照してください（`NihiPerfCAD-LibEditor` から GUI で作成できます）．標準ライブラリは英語ベース（`name` / `category` / `description`）で記述し，可能であれば `[name_i18n]`（`ja`, `zh-CN` 等）を併記してください．

---

## 4. 翻訳の改善について

作者が直接検証できる言語は **日本語と英語のみ** です．  
簡体字中国語 (`zh-CN`)・繁体字中国語 (`zh-TW`)・韓国語 (`ko`)・ドイツ語 (`de`)・フランス語 (`fr`)・スペイン語 (`es`) などの翻訳改善 PR は特に歓迎しています．

---

## 5. コミュニケーション・ライセンス

- 建設的で丁寧なやり取りを心がけてください．
- 本リポジトリへ提出された変更は，リポジトリのライセンス（[MIT License](LICENSE)）に準拠して公開されることに同意したものとみなします．
