# 變更紀錄

本專案的重要變更都記錄在這份文件。格式參考 [Keep a Changelog](https://keepachangelog.com/zh-TW/1.1.0/)，版本號遵循 [Semantic Versioning](https://semver.org/lang/zh-TW/)。

每個版本都會同時發布到 [GitHub Releases](https://github.com/doggy8088/mhtml/releases)、npm 的 [`mhtml-cli`](https://www.npmjs.com/package/mhtml-cli)，以及從 0.4.0 起的 crates.io [`mhtml`](https://crates.io/crates/mhtml)。

## [未發布]

### 新增

- Windows 閱讀器與安裝檔（`mhtml-windows-setup.exe`，x64 與 Arm64 合一，免系統管理員）：雙擊 Markdown 檔案直接開啟；在檔案總管選取檔案按空白鍵預覽，不必安裝 CLI。
  - 文件之間的連結可直接閱讀並返回，支援切換主題、列印、存成 PDF、匯出表格，並可讀取 UTF-16 與系統舊編碼（例如 Big5）的檔案。
  - 文件無法連上網路或其他檔案伺服器；按鍵偵測只在檔案總管位於前景時啟用。

### 效能

- 含大量表格的文件載入時間大幅縮短：1.1 MB、360 個表格的文件由超過 20 秒降為約 2 秒。

### 修正

- 安全性：未寫協定的圖片與連結（例如 `//host/a.png`）一律視為 `https:`，避免 Windows 在預覽時連往外部的共用資料夾。
- Windows：從網路共用資料夾（`\\server\share`）預覽時，文件旁的圖片可正常顯示。
- Windows：程式碼與 Mermaid 圖表的中文不再以細明體顯示。

## [0.9.0] - 2027-01-02

### 新增

- macOS Quick Look 擴充功能與管理子命令：`mhtml install-quicklook`、`mhtml quicklook-status`、`mhtml uninstall-quicklook`，支援在 Finder 選取 Markdown 檔案按空白鍵直接預覽，不開啟瀏覽器且保留雙擊預設開啟程式。
  - 支援六款內建主題同步（`mhtml config theme` 即時寫入擴充功能容器設定，自訂主題回退 `auto`）。
  - 保留 `ammonia` HTML 清理、嚴格 CSP＋隨機 nonce 與三層外部網路阻擋，超過 5 MB 的檔案降級顯示純文字預覽。
- macOS Universal `.pkg` 通用安裝包（`mhtml-macos-universal.pkg`）：支援 Apple Silicon（`arm64`）與 Intel（`x86_64`），免系統管理員密碼一次安裝 `mhtml` CLI（`~/.local/bin/mhtml`）與 `mhtml Quick Look.app`（`~/Applications/`），自動註冊啟用並同步內建主題；雙架構 Quick Look ZIP 與 Universal `.pkg` 皆經 Developer ID 簽署與 Apple 公證。
- Safari、Chrome、Edge 與 Firefox 四款瀏覽器的 Markdown 閱讀器擴充功能：支援在 GitHub／Gist 快速切換閱讀主題、依閱讀模式複製 HTML 與 Markdown 原文，並加入 Chrome 線上應用程式商店上架工具與隱私權頁面。
- 官方網站新增雙語 Quick Look 介紹頁（`/quicklook/`、`/en/quicklook/`）、瀏覽器擴充功能介紹頁（`/extension/`）、隱私權政策頁（`/extension/privacy/`），以及 `mhtml-macos-universal.pkg` 與 SHA-256 的直接下載連結。

### 修正

- 調整瀏覽器擴充功能首頁與隱私權政策版面，使其共用主站設計。

## [0.8.0] - 2026-12-30

### 新增

- 官方網站 [mhtml.gh.miniasp.com](https://mhtml.gh.miniasp.com/)：可在瀏覽器裡直接試用，內容不會上傳。
- Rust 函式庫可編譯到 `wasm32-unknown-unknown`（`default-features = false`）。原生平台的相依套件與輸出不變。
- 新增 `mhtml config` 子命令，不必手動編輯設定檔：
  - `mhtml config` 列出全部設定，含目前生效的值、`# default`（內建預設）與 `# unset`（未設定）。
  - `mhtml config <鍵>` 印出單一設定目前生效的值；`mhtml config <鍵> <值>` 寫入；`mhtml config --unset <鍵>` 移除，回到內建預設。
  - 寫入保留設定檔原有的註解：範本中被註解掉的 `# theme = "auto"` 會就地變成 `theme = "airmail"`；檔案不存在時以範本建立。
  - 寫入前先驗證鍵名、主題與 CSS 值，`theme` 指向不存在的主題會直接報錯，設定檔維持原樣。寫入採暫存檔加更名，途中斷不會留下半份檔案。
- `--config` 與 `--no-config` 改為全域旗標，寫在子命令前後皆可（`mhtml config theme airmail --config team.toml`）。
- 給 AI agent 的 skill：[`skills/mhtml/SKILL.md`](https://github.com/doggy8088/mhtml/blob/main/skills/mhtml/SKILL.md)，說明何時該用 mhtml，用法則以 `mhtml --help` 為準。安裝：`npx skills add doggy8088/mhtml --skill mhtml`。

### 變更

- 位置參數若剛好是 `config`（例如要轉換一個名為 `config` 的檔案），現在會被當成子命令；改寫成 `mhtml ./config out.html` 即可。
- `--help` 新增 LIMITS 一節，寫明不會有警告的限制：本機圖片不內嵌、一次只轉一個檔案、`.md` 連結不改寫、公式和圖表寫錯時結束碼仍是 0，以及含圖表的頁面約 2 MB。
- `--help` 補充專案共用設定的做法，以及 `--check` 失敗時仍會寫出檔案。
- 輸出檔是 Markdown 檔名（`.md`、`.markdown`、`.mdown`、`.mkd`、`.mkdn`、`.mdx`）時會拒絕執行，結束碼為 1。以前 `mhtml a.md b.md`，或剛好符合兩個檔案的 `mhtml *.md`，會把第二個 Markdown 檔覆寫成 HTML。

### 修正

- macOS 上 stdin 是已關閉的空 pipe 時（例如 `true | mhtml a.md a.html`，或 Python 的 `subprocess.run(input=b"")`），不再誤判為有傳入內容而以結束碼 2 結束。
- 內嵌 CSS 檔時，頁面的 `data-source` 只寫檔名，不再寫入路徑。以前預設設定檔的 `css` 會讓每個頁面都帶有完整路徑，包含使用者名稱；同一份文件的輸出也會因路徑的寫法不同而改變。
- `--help` 的 `--accent` 範例補上引號，直接貼進 shell script 也能執行。

## [0.7.0] - 2026-12-29

### 新增

- 三款內建的裝飾主題：`--theme airmail`（航空信）、`majolica`（台灣花磚）、`night-market`（台灣夜市，深色）。插圖是寫在 CSS 裡的 SVG，輸出仍是單一檔案。
- 自訂主題：一個資料夾放一份 `style.css` 就是一個主題，以 `--theme <名稱或路徑>` 或設定檔的 `theme` 套用。
  - 放入與內建範本同名的 HTML 檔即可覆寫，包含整頁骨架、頁首、頁尾，以及標題、清單、表格、程式碼、引用、Alerts、Mermaid 和目錄。
  - 範本以 `{{變數}}` 取得標題、語言、作者、日期、版本等內容。變數拼錯、漏掉必要變數或檔名不符時會報錯。
- `--init-theme <名稱或路徑>` 建立自訂主題，加上 `--full` 會一併複製內建的 HTML 範本。
- front matter 的 `author` 與 `date` 可在主題的頁首、頁尾顯示。
- Rust 函式庫新增 `Theme::from_dir`、`Theme::from_files`、`Theme::by_name`、`Theme::built_in_names` 與 `ThemeError`。

### 變更

- 內建的 light 與 dark 改為共用同一套 HTML 範本（`assets/themes/default/`），兩者只差在 CSS。內建主題的輸出不變。
- `--theme` 指定不存在的主題時，結束碼由 2 改為 1，錯誤訊息會列出查找的資料夾。
- 第一個 Markdown H1 之前若有手寫的 `<h1>` HTML，`--toc` 的目錄改放在 Markdown H1 之後。
- **破壞性變更（Rust 函式庫）**：
  - `Theme` 由 enum 改為 struct：`Theme::Auto`、`Theme::Light`、`Theme::Dark` 改為 `Theme::auto()`、`Theme::light()`、`Theme::dark()`，`as_str()` 改為 `name()`，且不再是 `Copy`。
  - `Page` 的 `theme` 改為參考，並新增 `author` 與 `date` 欄位。
  - `RenderOptions` 新增 `theme`，`Rendered` 新增 `author` 與 `date`，`enhance::Profile` 新增 `lists` 與 `tables`。
  - `style::theme_css` 的主題參數改為參考。

## [0.6.0] - 2026-11-24

### 新增

- `--content-only` 以靜態 HTML 呈現文件，方便在瀏覽器全選後貼到 Outlook 等應用程式。也可在設定檔或 Rust `Options` 設定 `content_only`。
- 自適應表格加入「匯出 CSV」。下載包含表頭與篩選後可見的列，依照目前的排序和欄位順序輸出為 UTF-8（含 BOM）。

## [0.5.0] - 2026-11-18

### 新增

- 新增 Rust 函式庫目標（crate 名稱同為 `mhtml`），命令列改為其上的薄殼，兩者共用同一條產出管道。
  - `mhtml::to_html(markdown, &Options)` 輸入 Markdown，輸出完整的單一檔案 HTML 頁面（`Document`）。
  - `Document` 提供 `html`、`body`、`title`、`lang`、`warnings` 等欄位，並實作 `Display`。
  - `Options` 對應命令列旗標與設定檔，`Options::default()` 與「無旗標、無設定檔」的預設完全一致，並提供 `with_title`、`with_theme`、`with_css` 等串接方法。
  - 低階的 `render::render`、`Page`、`style`、`theme` 維持公開，可單獨使用。
- 新增 Cargo feature `cli`（預設開啟）。以 `default-features = false` 相依時為純轉換函式庫，不會引入 clap、toml、serde、open、dirs。
- 從 0.4.0 起發布到 crates.io，之後的版本由 release workflow 以 Trusted Publishing（OIDC）自動發布。

### 變更

- 樣式捷徑（accent、width、font、font-size）的錯誤型別改為具名的 `InvalidCssValue`，函式庫對外不再外洩 `anyhow`。命令列的錯誤訊息與結束碼不變。
- crate 只打包 `src/`、`assets/`、LICENSE 與 README，不再夾帶測試、文件截圖、npm 與 CI 檔案。

### 其他

- README（中、英）新增「當成 Rust 函式庫使用」章節。
- CI 新增不含 `cli` feature 的建置檢查，以及 `cargo doc` 警告檢查。
- 新增這份變更紀錄。

## [0.4.0] - 2026-11-05

### 新增

- 可省略 INPUT 從 stdin 讀入：`cat a.md | mhtml` 不必再加 `-` 就能預覽管線輸入的 Markdown。
- stdin 有管線資料又給了檔名 INPUT 時，以結束碼 2 報錯並提示改用 `-`，避免管線被靜默忽略（僅 Unix）。
- 直接在終端機執行 `mhtml`，或 stdin 只有空白時，以結束碼 2 顯示用法說明。

### 變更

- 預覽暫存檔名由 `<名稱>-<pid>.html` 改為 `<名稱>-<mhtml 版本>-<雜湊>.html`。雜湊取最終 HTML 的 FNV-1a 64 位元，同一頁面、同一版本永遠得到同一路徑，內容或旗標不同則是不同檔案，不會覆蓋瀏覽器開著的頁面。

## [0.3.0] - 2026-11-05

### 新增

- 自適應呈現（預設開啟，`--no-enhance` 關閉）：
  - 依文件類型與結構自動裝飾：章節編號徽章、主題圖示、閱讀時間、屬性表、卡片清單、狀態徽章等。
  - 表格可排序（三態）、篩選、調整欄寬、固定表頭，窄螢幕自動堆疊成卡片。
  - 側欄目錄標示目前章節、閱讀進度條與回頂部按鈕。
  - 程式碼區塊右上角新增 hover 顯示的複製圖示。
- 表格欄位可拖曳搬移順序，也能用鍵盤 Alt/Ctrl+←/→ 搬移；排序門檻放寬為 2 個資料列。
- CJK 友好強調：`**標籤：**內容`、`**「引號」**` 等中文常見寫法可正確渲染成粗體，英文維持 CommonMark 行為。
- 未配對強調的診斷警告（含行號），以及讓文件流程把關用的 `--check` 旗標。

### 修正

- 價格不再被誤判為行內數學式，例如 `$3.69$148`、`$2.44 > glm $1.43`。

## [0.2.2] - 2026-10-28

### 修正

- 保留圖片的 `data:image/...` 內嵌圖。之前被 sanitize 移除，導致內嵌圖片無法顯示；其他屬性上的 `data:` URL 仍一律移除。

## [0.2.1] - 2026-10-26

### 修正

- 行內數學容錯：`$ L $`、`$L $`、`$ L$` 這類分隔符號內側有空白的寫法也能解析；像句子的配對與價格維持原樣，不會被誤判成公式。

## [0.2.0] - 2026-10-26

### 新增

- 支援 Mermaid 圖表：` ```mermaid ` 區塊由頁面內嵌的 Ondine（Rust/WASM）渲染器在瀏覽器即時轉成 SVG，維持單一檔案、離線可用。
  - 只有文件含 Mermaid 圖表時才內嵌渲染器，一般頁面仍不含 JavaScript。
  - 產生的 SVG 會先經過白名單清理；圖表顏色沿用主題變數。
  - 新增 `--no-mermaid`／`--mermaid` 旗標與設定檔 `mermaid` 選項。

## [0.1.2] - 2026-10-15

### 修正

- 拒絕把 HTML 輸出覆寫到 Markdown 原始檔：OUTPUT 與 INPUT 是同一個檔案（包括相對路徑、絕對路徑與符號連結等不同寫法）時，以結束碼 1 結束，原始檔不會被動到。

### 其他

- 重寫 `--help`，讓人類與 AI agent 都能直接學會使用：加入快速上手、給 agent 的使用原則、輸出約定、範例與疑難排解；`-h` 維持簡短。
- README 加入淺色、深色預覽截圖。
- 新增 `scripts/bump-version.js`、`make bump` 與 bump-and-release 專案 skill。

## [0.1.1] - 2026-10-15

### 其他

- npm 改用 Trusted Publishing（OIDC）發布，不再需要 `NPM_TOKEN`。

## [0.1.0] - 2026-10-15

第一個公開版本。

### 新增

- 把 Markdown 轉成美觀、自足的單一 HTML 檔案：`mhtml input.md output.html`，也能用 `-` 與 stdin、stdout 串接。
- 支援 CommonMark 與 GFM 擴充（表格、刪除線、任務清單、腳註、Alerts）、定義清單、標題屬性與 YAML front matter；標題自動產生 GitHub 風格錨點。
- 預設 sanitize 輸出，移除 `<script>`、事件屬性等危險內容；`--unsafe-html` 可關閉。
- 深淺色主題（`--theme auto|light|dark`）、內建樣式，以及多層次的自訂 CSS（`--css`、CSS 變數、樣式捷徑）。
- 預覽模式：省略 OUTPUT 時寫入暫存檔並以預設瀏覽器開啟，相對路徑的圖片仍能正常顯示。
- 程式碼區塊語法醒目提示（支援深淺色）。
- 數學公式（以 MathML 輸出，離線可用、不需 JavaScript）與 `--toc` 目錄。
- 依作業系統標準位置讀取設定檔，優先順序為內建預設 < 設定檔 < 命令列旗標。
- npm 包裝層 `mhtml-cli`：安裝時下載對應平台的預先編譯執行檔並以 SHA-256 驗證。
- 提供 macOS、Linux、Windows 的 x64 與 arm64 預先編譯執行檔。

[0.8.0]: https://github.com/doggy8088/mhtml/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/doggy8088/mhtml/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/doggy8088/mhtml/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/doggy8088/mhtml/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/doggy8088/mhtml/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/doggy8088/mhtml/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/doggy8088/mhtml/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/doggy8088/mhtml/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/doggy8088/mhtml/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/doggy8088/mhtml/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/doggy8088/mhtml/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/doggy8088/mhtml/releases/tag/v0.1.0
