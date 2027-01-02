# mhtml

[English](README.en.md) | **繁體中文**

把 Markdown 轉成漂亮、**單一檔案、可離線開啟**的 HTML 頁面。以 Rust 撰寫，單一原生執行檔，Windows／macOS／Linux 皆可使用，並提供 npm 安裝方式。

**線上試用**：[mhtml.gh.miniasp.com](https://mhtml.gh.miniasp.com/)，直接在瀏覽器裡轉換，內容不會上傳。

[瀏覽器擴充功能](extension/README.md) 支援 Safari、Chrome、Edge 和 Firefox。在 GitHub 或 Gist 按「美化版」即可閱讀，偏好設定也可開啟 `.md` 原始檔自動排版。

```sh
mhtml README.md                    # 轉成暫存 HTML 並在預設瀏覽器開啟，快速預覽
mhtml README.md README.html        # 輸出成 HTML 檔案
mhtml README.md out.html --theme dark --css my.css
```

<p align="center">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-light.png" alt="mhtml light theme" width="49%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-dark.png" alt="mhtml dark theme" width="49%">
</p>

## 特色

- **預覽模式**：只給輸入檔，就會產生暫存 HTML 並用預設瀏覽器開啟（相對路徑的圖片仍可正常顯示）。暫存檔名為 `<名稱>-<mhtml 版本>-<內容雜湊>.html`（stdin 的名稱為 `Markdown`）：同樣的頁面得到同一個路徑，內容、選項或版本不同則是另一個檔案，不會覆蓋瀏覽器正開著的頁面。
- **深色／淺色主題**：`--theme auto|light|dark`，`auto` 會跟隨系統設定，不需要 JavaScript。
- **裝飾主題**：航空信 `airmail`、花磚 `majolica`、夜市 `night-market`，插圖都內嵌在頁面裡。詳見下方〈裝飾主題〉。
- **容易客製化樣式**：用 CSS 變數、快捷旗標、自訂 `.css` 檔或設定檔調整外觀。
- **自訂主題**：一個資料夾放一份 `style.css` 就是一個主題，想改 HTML 時再放同名範本覆寫。詳見下方〈自訂主題〉。
- **設定檔**：把常用偏好寫在 OS 標準設定資料夾，命令列旗標可隨時覆寫；`mhtml config` 可直接讀寫單一設定（例如 `mhtml config theme airmail`）。
- **常見語法幾乎都支援**：CommonMark、GFM（表格、任務清單、刪除線、腳註、Alerts）、定義清單、front matter、程式碼語法上色、LaTeX 數學公式（MathML，離線，容許 `$ L $` 這種寬鬆寫法）、Mermaid 流程圖／時序圖等（內嵌 Ondine 渲染器，離線可用）、目錄。
- **CJK 友好強調與檢查**：`**標籤：**內容`、`這是**「引號」**文字` 這類寫法會正確變成粗體（嚴格 CommonMark／GitHub 會把 `**` 原樣顯示）；未配對的強調記號一律會在 stderr 印出含行號的警告，加上 `--check` 可回傳非 0 結束碼，方便在 CI 把關。
- **預設安全**：輸出會經過 sanitize，移除 `<script>`、`onerror`、`javascript:` 等（圖片的 `data:image/...` 內嵌圖會保留）；需要時可用 `--unsafe-html` 關閉。
- **依內容結構自動調整版面**（預設開啟，`--no-enhance` 關閉）：長文件有側欄目錄、`標籤：內容` 清單變成屬性表、少量短項目變成卡片、表格可排序／篩選／拖曳欄寬／拖曳搬移欄位／固定表頭、程式碼區塊滑過顯示複製鈕、CJK 文件自動設定 `lang` 與行距。詳見下方〈自適應呈現〉。
- **輸出自成一體**：CSS 內嵌，沒有外部相依，可直接寄送或存檔。

## 安裝

### npm

```sh
npm install -g mhtml-cli     # 之後使用 `mhtml` 指令
npx mhtml-cli README.md      # 或不安裝直接執行
```

> npm 上的 `mhtml` 名稱已被其他套件使用，因此套件名為 `mhtml-cli`，指令名稱仍是 `mhtml`。
> 套件本身只是極簡的包裝層（零相依），安裝時會從 GitHub Releases 下載對應平台的原生執行檔並驗證 SHA-256。
> 可用環境變數 `MHTML_DOWNLOAD_BASE`（鏡像站）、`MHTML_BINARY_PATH`（使用本機執行檔）、`MHTML_SKIP_DOWNLOAD` 調整。

### 預先編譯的執行檔

到 [Releases](https://github.com/doggy8088/mhtml/releases) 下載 `mhtml-<平台>.gz`（macOS／Linux／Windows，x64／arm64），解壓縮後放進 `PATH`。

### 從原始碼

```sh
cargo install --git https://github.com/doggy8088/mhtml   # 需要 Rust 1.88+
```

### macOS 通用安裝程式與 Quick Look 預覽（選用）

在 macOS 13+（Apple Silicon / Intel）推薦直接下載已公證的通用安裝包 [`mhtml-macos-universal.pkg`](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg)（[SHA-256](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg.sha256)，不需系統管理員密碼），一次完成以下安裝：

- `mhtml` CLI → `~/.local/bin/mhtml`（若 `~/.zprofile` 與 `~/.zshrc` 均未包含 `.local/bin`，會自動補上 `PATH` 設定）
- `mhtml Quick Look.app`（含 Finder 預覽擴充功能）→ `~/Applications/mhtml Quick Look.app`（自動註冊、啟用並同步內建主題）

也可先透過 npm 等方式安裝 CLI，再單獨安裝原生 Quick Look 擴充功能，在 Finder 選取 Markdown 檔案按空白鍵直接以 mhtml 排版預覽（不開啟瀏覽器，且保留原本的雙擊預設開啟程式）。詳見 [Quick Look 說明頁](https://mhtml.gh.miniasp.com/quicklook/)。

```sh
mhtml install-quicklook    # 下載已公證安裝包、驗證簽章與 SHA-256、註冊並同步內建主題
mhtml quicklook-status     # 查看安裝路徑、版本、同步主題與啟用狀態
mhtml uninstall-quicklook  # 解除註冊並移除 App（保留 CLI 與設定檔）
```

執行 `mhtml config theme <主題>`（或 `--unset theme`）時，會自動將內建主題同步至 Quick Look（自訂主題回退為 `auto`）。若系統未自動啟用延伸功能，請到「系統設定 → 一般 → 登入項目與延伸功能 → 快速查看」開啟 `mhtml Quick Look`。

### Windows 閱讀器（選用，不需要 CLI）

下載並執行 [`mhtml-windows-setup.exe`](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-windows-setup.exe)（[SHA-256](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-windows-setup.exe.sha256)，支援 Windows 10 1809 以上與 Windows 11，x64／Arm64，不需系統管理員權限），適合只想閱讀 Markdown 的人：

- **雙擊** `.md`、`.markdown`、`.mdown`、`.mkd`、`.mkdn` 檔案，用獨立視窗閱讀。電腦上已有其他 Markdown 程式時，Windows 會詢問一次，選 mhtml 再按「一律」即可。
- 在檔案總管選取檔案**按空白鍵**快速預覽，再按一次或按 `Esc` 關閉。用方向鍵換檔案時，預覽會跟著換。
- 按右下角的「⋯」可換主題、列印、存成 PDF，或改用瀏覽器開啟。主題等設定與 CLI 共用同一份[設定檔](#設定檔)。

文件裡的程式不會執行，文件也無法連上網路。空白鍵預覽只在檔案總管位於最上層時接收按鍵，不會收到你在其他程式輸入的內容。運作方式與開發說明見 [windows/README.md](windows/README.md)。

## 使用方式

> 🤖 **給 AI agent 與腳本**：`mhtml --help` 內含完整指南——快速上手、輸出契約（exit code、stdout／stderr 分工）、分類範例、樣式鉤子、設定檔與疑難排解。自動化時請一律指定 OUTPUT（或 `-`）或加上 `--no-open`，並加 `--no-config` 取得可重現的輸出。
>
> 想讓 agent 自己知道何時該用 mhtml，可以安裝 [skill](https://github.com/doggy8088/mhtml/blob/main/skills/mhtml/SKILL.md)：`npx skills add doggy8088/mhtml --skill mhtml`。

```text
mhtml [OPTIONS] <INPUT> [OUTPUT]
```

| 用法 | 說明 |
| --- | --- |
| `mhtml a.md` | 預覽模式：寫入暫存檔並用瀏覽器開啟 |
| `mhtml a.md a.html` | 輸出到檔案（不開瀏覽器，加 `--open` 才會開） |
| `mhtml - -` | 從 stdin 讀、寫到 stdout，例如 `cat a.md \| mhtml - -` |
| `mhtml a.md --no-open` | 預覽模式但不開瀏覽器，只印出暫存檔路徑 |
| `cat a.md \| mhtml` | 從 stdin 讀入並預覽（可省略 `-`）；要寫成檔案請用 `cat a.md \| mhtml - a.html` |

### 常用旗標

| 旗標 | 說明 |
| --- | --- |
| `-t, --theme <NAME\|PATH>` | 主題：`auto`（預設）、`light`、`dark`、`airmail`、`majolica`、`night-market`，或自訂主題的名稱／資料夾路徑 |
| `--init-theme <NAME\|PATH>` / `--full` | 建立自訂主題；加上 `--full` 會一併複製內建的 HTML 範本 |
| `-c, --css <FILE\|URL>` | 加入自訂樣式，可重複；本機檔案內嵌，URL 以 `<link>` 引用 |
| `--no-default-style` | 不使用內建樣式，完全自己來 |
| `--accent <COLOR>` | 連結／強調色，例如 `"#e11d48"` |
| `--width <LENGTH>` | 內容欄最大寬度，例如 `960px`、`80ch` |
| `--font <FONT>` / `--font-size <LENGTH>` | 字型堆疊與基準字級 |
| `--title <TEXT>` | 網頁標題（預設：front matter `title` → 第一個 H1 → 檔名） |
| `--lang <LANG>` | `<html lang>`（預設：CJK 文件自動偵測為 `zh-Hant`／`zh-Hans`／`ja`／`ko`，其餘 `en`） |
| `--toc` / `--toc-title <TEXT>` | 在第一個 H1 之後加入目錄（沒有 H1 時放最前面）與其標題 |
| `--no-highlight` | 關閉程式碼語法上色 |
| `--no-math` | 關閉 `$…$` / `$$…$$` 數學公式 |
| `--no-mermaid` | 關閉 ```` ```mermaid ```` 圖表渲染，保留為程式碼區塊 |
| `--no-enhance` | 關閉自適應呈現，回到靜態樣式 |
| `--content-only` | 只呈現文件內容，方便複製到 Outlook 等應用程式 |
| `--smart-punctuation` | 彎引號、破折號、刪節號 |
| `--unsafe-html` | 保留 Markdown 內的原始 HTML（含 script），僅用於可信任的內容 |
| `--check` | 有未配對的粗體／斜體記號時回傳非 0 結束碼（警告不論有無此旗標都會印在 stderr） |
| `--base <URL>` | 相對連結／圖片的 `<base href>`（預覽模式預設為 Markdown 所在資料夾） |
| `--config <FILE>` / `--no-config` | 指定或略過設定檔 |
| `--init-config` / `--print-config-path` | 建立範本設定檔／印出設定檔位置 |

開關類旗標都有成對的反向版本（例如 `--toc` / `--no-toc`），用來在單次執行時覆蓋設定檔。

### 複製到 Outlook

使用[瀏覽器擴充功能](extension/README.md#複製整份文件)時，按美化版上方的「複製」即可複製整份文件。支援 HTML 的編輯器可貼上排版結果，純文字編輯器會收到 Markdown 原文。若只要純文字，先按「顯示原文」再複製。

執行 `mhtml a.md --content-only` 開啟預覽，接著在瀏覽器全選、複製並貼到 Outlook。頁面保留標題、清單、連結、圖片和表格等 HTML 結構，使用瀏覽器的基本樣式。任務狀態以文字呈現，公式和 Mermaid 保留原文。此模式會略過主題、自訂 CSS、目錄及互動功能，並淨化原始 HTML。

也可以在設定檔設為 `content_only = true`，需要一般輸出時再加 `--no-content-only`。

## 設定檔

不想每次都帶一長串參數，可以把偏好寫進設定檔。**設定檔與命令列旗標並存**，優先順序為：

> 內建預設 < 設定檔 < 命令列旗標

預設位置（依作業系統的慣例）：

| 系統 | 路徑 |
| --- | --- |
| macOS | `~/Library/Application Support/mhtml/config.toml` |
| Linux | `$XDG_CONFIG_HOME/mhtml/config.toml`（通常是 `~/.config/mhtml/config.toml`） |
| Windows | `%APPDATA%\mhtml\config.toml` |

也可以用 `--config <FILE>` 或環境變數 `MHTML_CONFIG` 指定其他位置。執行 `mhtml --init-config` 會在預設位置建立一份附說明、全部註解掉的範本（不會覆寫既有檔案）。

### 設定預設主題

一行指令就會寫進設定檔；檔案不存在時自動建立，原本的註解也會保留：

```sh
mhtml config theme night-market     # 寫入
mhtml config theme                  # 讀出目前生效的值
mhtml config                        # 列出全部設定與預設值
```

想自己編輯設定檔也可以：

1. 執行 `mhtml --init-config` 建立設定檔，指令會印出它的位置。已經有設定檔時，用 `mhtml --print-config-path` 查位置。
2. 在設定檔裡把 `# theme = "auto"` 改成想要的主題，記得拿掉開頭的 `#`：

   ```toml
   theme = "night-market"
   ```

之後執行 `mhtml a.md` 就會套用這款主題。單次想換別款時加上 `--theme light`，想完全略過設定檔則用 `--no-config`。

### 用命令列改設定

`mhtml config` 讀寫的就是上面那份設定檔；`--config <FILE>` 或 `MHTML_CONFIG` 可以指定別份。

| 指令 | 作用 |
| --- | --- |
| `mhtml config` | 列出全部設定：目前生效的值、`# default`（內建預設）與 `# unset`（未設定） |
| `mhtml config theme` | 印出單一設定目前生效的值；沒有值時結束碼為 1 |
| `mhtml config theme airmail` | 寫入設定 |
| `mhtml config css a.css b.css` | 清單類的設定可以給多個值 |
| `mhtml config --unset theme` | 移除設定，回到內建預設 |

- 寫入會保留設定檔的註解：範本裡被註解掉的 `# theme = "auto"` 會就地變成 `theme = "airmail"`，其餘說明與設定不動；檔案裡沒提到的鍵加在最後。
- 寫入前先驗證：鍵名打錯、主題不存在、CSS 值不合法都會直接報錯，設定檔維持原樣。
- 清單類的設定在列出時以 TOML 陣列表示，例如 `css = ["a.css", "b.css"]`。

### 所有設定

```toml
# "auto" | "light" | "dark" | "airmail" | "majolica" | "night-market" | 自訂主題的名稱或路徑
theme = "dark"
lang = "zh-TW"
accent = "#e11d48"
width = "900px"
font = "'Noto Sans TC', system-ui, sans-serif"
font_size = "17px"

toc = true
toc_title = "目錄"

highlight = true               # 程式碼語法上色
math = true                    # 數學公式
mermaid = true                 # Mermaid 圖表
enhance = true                 # 自適應呈現
smart_punctuation = false
unsafe_html = false
default_style = true           # false = 不使用內建樣式
open_browser = true            # 預覽模式是否自動開啟瀏覽器

# 額外樣式：相對路徑以「設定檔所在資料夾」為基準，支援 "~/" 與 http(s) URL
css = ["my-style.css"]
custom_css = """
h1 { letter-spacing: .02em; }
"""
```

鍵名打錯時會直接報錯並列出所有合法鍵，不會被默默忽略。樣式的套用順序為：內建樣式 → 自訂主題 → `accent` 等捷徑 → 設定檔 `css` → `custom_css` → 命令列 `--css`，越後面越優先。

## 自訂樣式

內建樣式完全由 CSS 變數驅動，你的 CSS 通常只需要覆寫幾個變數：

```css
:root {
  --mhtml-accent: #e11d48;
  --mhtml-max-width: 70ch;
  --mhtml-font: Georgia, "Noto Serif TC", serif;
}

/* 針對深色模式 */
@media (prefers-color-scheme: dark) {
  :root { --mhtml-bg: #000; }
}
```

| 變數 | 用途 |
| --- | --- |
| `--mhtml-bg` / `--mhtml-fg` / `--mhtml-muted` | 背景／文字／次要文字色 |
| `--mhtml-accent` | 連結與強調色 |
| `--mhtml-border` | 分隔線與邊框 |
| `--mhtml-code-bg` / `--mhtml-code-fg` / `--mhtml-inline-code-bg` | 程式碼區塊與行內程式碼 |
| `--mhtml-quote-border` / `--mhtml-table-stripe` / `--mhtml-mark` | 引用線、表格斑馬紋、`<mark>` |
| `--mhtml-note` / `-tip` / `-important` / `-warning` / `-caution` | GFM Alerts 顏色 |
| `--mhtml-font` / `--mhtml-mono` / `--mhtml-font-size` / `--mhtml-line-height` | 字型與字級 |
| `--mhtml-max-width` / `--mhtml-radius` | 內容欄寬與圓角 |

`<html>` 帶有 `data-theme` 屬性，內容是主題名稱（例如 `auto`、`dark`、`airmail`），可用 `html[data-theme="dark"]` 撰寫僅在特定主題生效的規則。程式碼上色的 token 使用 `.hl-*` class，同樣可以覆寫。

## 裝飾主題

<p align="center">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-airmail.png" alt="mhtml airmail theme" width="32%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-majolica.png" alt="mhtml majolica theme" width="32%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-night-market.png" alt="mhtml night-market theme" width="32%">
</p>

| 名稱 | 風格 | 底色 |
| --- | --- | --- |
| `airmail` | 航空信：紅藍斜紋信封邊、台灣藍鵲郵票與郵戳；front matter 有 `author`、`date` 時顯示在寄件人位置 | 淺色 |
| `majolica` | 台灣老屋花磚：頁首與頁尾各一排花磚，標題置中 | 淺色 |
| `night-market` | 台灣夜市：成串燈籠、霓虹招牌標題、燈泡分隔線與攤販街景 | 深色 |

```sh
mhtml a.md a.html --theme night-market
```

想每次都用同一款，可以[設成預設主題](#設定預設主題)。

插圖都是寫在 CSS 裡的 SVG（`data:` 網址），輸出仍是單一檔案，離線開啟也不會破圖。這三款不隨系統切換深淺色；`--accent`、`--css` 等選項照常可用。

想以它們為底改出自己的主題，可以從 [`assets/themes/`](https://github.com/doggy8088/mhtml/tree/main/assets/themes) 複製資料夾，再改成別的資料夾名稱（內建名稱不能重複使用）。`night-market` 內建時用深色的程式碼上色，複製後會改用淺色那組，要自行補上 `.hl-*` 的顏色。

## 自訂主題

一個主題就是一個資料夾，最少只要一份 `style.css`：

```sh
mhtml --init-theme corp            # 建立主題，印出 style.css 的位置
mhtml a.md a.html --theme corp     # 用名稱套用
mhtml a.md a.html --theme ./corp   # 或直接指定資料夾路徑
```

用名稱指定的主題放在預設設定檔旁的 `themes/<名稱>/`。設定檔也能寫 `theme = "corp"` 或路徑（相對路徑以設定檔所在資料夾為基準）。

內建的 `light` 與 `dark` 共用同一套 HTML 範本，只差在 CSS。自訂主題的 `style.css` 疊加在內建樣式之後，只要寫想改的部分；它與 light／dark 無關，不會自動跟隨系統切換。沒寫到的顏色（含程式碼上色）沿用淺色的值，所以深色底的主題要自行覆寫這些變數與 `.hl-*`。想跟隨系統時，在 CSS 內寫 `@media (prefers-color-scheme: dark)` 即可。

### 覆寫 HTML 範本

在主題資料夾放一個與內建範本同名的檔案，就會取代那一份，其餘沿用內建版本：

```text
corp/
├── style.css
├── header.html
└── elements/
    └── code.html
```

例如 `header.html`：

```html
<header class="site-header">{{title}} · {{author}}</header>
```

| 檔案 | 用途與專屬變數 |
| --- | --- |
| `page.html` | 整頁骨架：`{{head}}`、`{{header}}`、`{{content}}`、`{{footer}}`、`{{scripts}}` |
| `header.html`、`footer.html` | 內容上方與下方，內建版本是空的 |
| `elements/heading.html` | 標題：`{{level}}`（1–6） |
| `elements/list.html` | 清單：`{{kind}}`（`ul` 或 `ol`） |
| `elements/table.html` | 表格外框，`{{content}}` 是整個 `<table>` |
| `elements/code.html` | 程式碼區塊：`{{language}}` |
| `elements/quote.html` | 引用 |
| `elements/alert.html` | GFM Alerts：`{{kind}}`（`note`、`tip`、`important`、`warning`、`caution`） |
| `elements/mermaid.html` | Mermaid 圖表，`{{content}}` 是圖表原始碼 |
| `elements/toc.html` | `--toc` 目錄與側欄目錄：`{{title}}` |

- **文字變數**：`page.html`、`header.html`、`footer.html` 可用 `{{title}}`、`{{lang}}`、`{{theme}}`、`{{version}}`，以及取自 front matter 的 `{{author}}`、`{{date}}`（沒有就留空）。內容都已跳脫。
- **元素變數**：`elements/` 的範本都有 `{{content}}` 與 `{{attrs}}`（組好的 id 與 class）。請保留兩者，錨點、表格控制項、圖表和側欄目錄都靠它們運作。
- **檢查**：範本只有變數替換，沒有條件與迴圈。變數拼錯、漏掉必要變數，或資料夾內有不認得的 `.css`／`.html` 檔，都會報錯並指出檔名。
- **從內建範本改起**：`mhtml --init-theme corp --full` 會複製全部範本。只留下要改的檔案，其餘刪掉，日後才會跟著 mhtml 更新。
- **資源**：輸出是單一檔案，主題內的相對路徑（例如 `url(logo.png)`）不會內嵌，請改用 `data:` 或 http(s) 網址。
- **信任**：`style.css`、`page.html`、`header.html`、`footer.html` 會原樣放進頁面（含 script），使用別人的主題前請先看過內容。元素範本會與 Markdown 一起淨化，用到會被移除的標籤或屬性時會報錯。

`--content-only` 不套用主題；`--no-default-style` 只移除內建 CSS，主題仍然有效。

## 自適應呈現

mhtml 會讀取文件的結構，自動決定版面與元件樣式；文字內容、順序與標題錨點都不會被更動。

| 偵測到的結構 | 呈現方式 |
| --- | --- |
| 多章節長文件（H2+H3 ≥ 8） | 寬螢幕顯示固定側欄目錄並標示目前章節；子項目太多時自動摺疊 |
| 含 6 欄以上的寬表格 | 內容欄放寬到 `--mhtml-wide-width`（預設 1160px） |
| 沒有標題的長篇文字（逐字稿等） | 窄版閱讀欄、加大行距，以檔名作為頁面標題；`———— 文字 ————` 變成置中分隔標籤 |
| 每項都是 `標籤：內容` 的清單 | 兩欄屬性表（`ul.kv`） |
| 3–8 個短而扁平的項目 | 卡片（`ul.cards`、`ol.cards.steps`） |
| 開頭粗體的長編號重點 | 編號面板（`ol.findings`） |
| 表格 | 依列數／欄數／字數加上 sortable（2 列以上）、filterable、resizable、long（固定表頭捲動框）、stackable（窄螢幕變卡片）等 class；可點欄名排序（三態）、拖曳表頭搬移欄位順序（Alt+←/→ 鍵盤亦可），「還原順序與欄寬」按鈕連列順、欄順與欄寬一起復原；`✅ ⚠️ ❌ ※` 開頭的儲存格變成徽章 |
| 標題 | `2.1 標題` 的章節編號變徽章、H2 依主題加上 Emoji 圖示、`主標 — 副標` 拆成兩行、標題下方顯示閱讀時間 |

互動功能來自一段內嵌的小型腳本，只有在頁面有表格、程式碼或側欄目錄時才會加入；程式碼區塊在滑鼠滑過時於右上角淡入複製圖示，點擊即複製程式碼內容；關掉 JavaScript 時頁面仍可正常閱讀，列印時所有控制項都會隱藏。

表格的「匯出 CSV」會下載目前的表頭與篩選後可見的列，沿用當下的列順序和欄位順序。檔案使用 UTF-8（含 BOM），方便用 Excel 開啟。看起來像試算表公式的欄位會加上轉義字元。

## 支援的 Markdown 語法

標題（含 `{#自訂-id}` 與自動錨點）、段落、粗體／斜體／刪除線（CJK 友好強調：`**標籤：**內容` 這類緊鄰全形標點的寫法會正確配對）、行內與區塊程式碼（語法上色）、連結與圖片、清單與巢狀清單、**任務清單**、**表格**（含對齊）、引用、**GFM Alerts**（`> [!NOTE]`）、分隔線、**腳註**、**定義清單**、**數學公式**（`$…$`、`$$…$$`、` ```math `）、YAML front matter、內嵌 HTML（`<details>`、`<kbd>`、`<img>` 等，經 sanitize）。

## 安全性

Markdown 允許夾帶原始 HTML。為了安全地預覽不可信的檔案，預設會以白名單 sanitize 輸出（移除 `<script>`、事件屬性、`javascript:` 連結等）。僅在內容可信時才使用 `--unsafe-html`。

## 當成 Rust 函式庫使用

轉換引擎本身就是一個 Rust 函式庫（`src/lib.rs`），命令列只是包在它外面的一層薄殼；你自己的 CLI 或 App 不必呼叫外部執行檔，就能產出完全相同的頁面。

```toml
[dependencies]
mhtml = { git = "https://github.com/doggy8088/mhtml" }

# 只要函式庫：連 clap、toml 與開瀏覽器用的相依套件都不裝
# mhtml = { git = "https://github.com/doggy8088/mhtml", default-features = false }
```

```rust
use mhtml::{Options, Theme};

let options = Options::default()
    .with_title("Release notes")
    .with_theme(Theme::dark());

let doc = mhtml::to_html("# v1.2.0\n\n- 更快\n- 更小", &options)
    .expect("樣式選項合法");
std::fs::write("notes.html", &doc.html).expect("寫入失敗");
```

`doc.html` 是完整的單一檔案頁面，另外還有 `title`、`lang`、`body`（單獨的 `<main>` 內容）、`warnings`（GitHub 會留下字面的強調符號）與 `uses_highlight` / `uses_mermaid`。

`Options` 對應命令列旗標與設定檔：`title`、`lang`、`theme`、`base`、`default_style`、`enhance`、`content_only`、`toc` 與 `toc_title`、`highlight`、`math`、`mermaid`、`smart_punctuation`、`unsafe_html`，以及 `accent` / `width` / `font` / `font_size` 捷徑與 `extra_css`（`CssSource::Inline` 或 `CssSource::Link`）。欄位都是公開的，所以也能用結構更新語法：

```rust
let options = mhtml::Options { unsafe_html: true, ..Default::default() };
```

裝飾主題用 `Theme::by_name("airmail")` 取得。自訂主題用 `Theme::from_dir(path)` 從資料夾載入，或用 `Theme::from_files(name, files)` 從記憶體建立，再交給 `with_theme`。

更底層的階段同樣公開：`render::render` 把 Markdown 轉成已淨化的內容與文件特徵，`Page` 則把你自備的內容包成完整頁面。完整 API 請看 `cargo doc --no-deps --open`。

## 開發

```sh
make help      # 列出所有常用任務
make check     # fmt + clippy + 全部測試（等同 CI）
make preview   # 在瀏覽器預覽 examples/example.md
make themes    # 列出內建與自訂主題（themes-builtin、themes-custom 只列其中一種）
make release   # 最佳化建置 target/release/mhtml
make tag       # 檢查版本一致後建立本機 vX.Y.Z tag
make quicklook           # 建置目前 Mac 架構的 Quick Look App 與擴充功能
make quicklook-install   # 建置、開發簽署並安裝本機 Quick Look 版本
make quicklook-status    # 查詢本機 Quick Look 安裝與啟用狀態
make quicklook-uninstall # 解除註冊並移除本機 Quick Look 版本
make quicklook-package   # 正式 Developer ID 簽署、Apple 公證並打包指定架構 ZIP
make macos-pkg           # 建置、簽署並公證通用 macOS .pkg 安裝包（CLI + Quick Look）
```

Windows 閱讀器與安裝檔在 Windows 上用 `pwsh windows/build.ps1` 建置，詳見 [windows/README.md](windows/README.md)。

### 網站

[mhtml.gh.miniasp.com](https://mhtml.gh.miniasp.com/) 的原始碼在 `site/`，是沒有框架的靜態網頁。「試用」區塊把同一個 Rust 函式庫編譯成 WebAssembly，在瀏覽器裡執行。

```sh
rustup target add wasm32-unknown-unknown   # 只需一次
make site-serve    # 建置並在 http://localhost:4173 預覽
make site-test     # 建置並測試，包含與命令列輸出逐位元組比對
make site-images   # 重新產生圖示與社群分享圖（需要 Chrome 與 ImageMagick）
```

| 路徑 | 內容 |
| --- | --- |
| `site/src/` | 頁面範本、樣式與前端程式 |
| `site/locales/` | 中文與英文文案，兩份的鍵必須一致 |
| `site/content/` | 首頁展示與試用範例的 Markdown |
| `site/wasm/` | 函式庫的 WebAssembly 介面 |
| `site/build.mjs` | 產生 `site/dist/`（不進版控） |

推送到 `main` 後，`.github/workflows/website.yml` 會測試並發佈到 GitHub Pages。自訂網域設定在 repo 的 Pages 設定裡，用 workflow 發佈時 `CNAME` 檔不會生效。

已知限制：瀏覽器版用另一套正規表示式引擎，少了 7 種語法定義：JavaScript (Babel)、PowerShell、ARM Assembly、Hosts File、Regular Expressions (Elixir)、Salt State 與 VimHelp。JSX 屬於第一種，因此不會上色；`js` 改用另一份 JavaScript 定義，顏色略有不同，QML 也是。

### 發佈新版本

發佈：同步更新 `Cargo.toml` 與 `npm/package.json` 的版本號，然後 `git tag vX.Y.Z && git push --tags`；GitHub Actions 會建置六個平台的執行檔、建立 Release 並透過 npm Trusted Publishing（OIDC，不需要 token 密鑰）發佈 npm 套件。

## 授權

[MIT](LICENSE) © 2026 Will 保哥
