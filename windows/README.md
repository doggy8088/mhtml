# mhtml 的 Windows 閱讀器

`mhtml-reader.exe` 讓不使用命令列的人也能閱讀 Markdown：雙擊開啟檔案，或在檔案總管按空白鍵預覽。排版由 [mhtml 函式庫](../src/lib.rs)產生，讀取同一份設定檔，結果與 `mhtml FILE` 相同。

![在檔案總管選取 example.md 後按空白鍵，以航空信主題預覽](../docs/windows-reader.png)

| 執行方式 | 作用 |
| --- | --- |
| `mhtml-reader FILE` | 用獨立視窗開啟檔案，關閉視窗即結束 |
| `mhtml-reader` | 先詢問要開啟哪個檔案（開始功能表的捷徑） |
| `mhtml-reader --background` | 常駐並等待空白鍵，由安裝檔設定為登入時啟動 |

## 建置與測試

需要 Rust（含 MSVC 建置工具）與 [Inno Setup 6](https://jrsoftware.org/isinfo.php)。

```powershell
pwsh windows/build.ps1              # x64 與 Arm64，輸出 windows/dist/mhtml-windows-setup.exe
pwsh windows/build.ps1 -Arch x64    # 沒有 Arm64 建置工具時
cargo test --manifest-path windows/Cargo.toml
```

安裝後可執行端對端測試，實際操作檔案總管。測試會送出真實按鍵；在使用中的電腦請加上 `-Idle 30`，它會等電腦閒置 30 秒才開始，有人操作時立刻停止。

```powershell
pwsh windows/test/e2e.ps1 -Reader "$env:LOCALAPPDATA\Programs\mhtml\mhtml-reader.exe" -Idle 30
```

## 結構

| 檔案 | 內容 |
| --- | --- |
| [src/page.rs](src/page.rs) | 把文件與附近的圖片變成只存在於閱讀器內的網站，決定哪些要求可以回應 |
| [src/window.rs](src/window.rs) | 視窗與 WebView2、連結的去向、標題列顏色、WebView2 異常時的復原 |
| [src/reader.js](src/reader.js) | 右下角選單與關閉視窗的按鍵 |
| [src/background.rs](src/background.rs) | 空白鍵預覽：何時接收按鍵、跟隨選取、閒置後釋放記憶體 |
| [src/explorer.rs](src/explorer.rs) | 找出最上層檔案總管（含 Windows 11 分頁）或桌面所選的檔案 |
| [installer/mhtml.iss](installer/mhtml.iss) | 安裝檔：檔案關聯、登入時啟動，以及解除安裝時還原 |

## 安全與隱私

- **文件碰不到外界**：每個網路要求都由 `page.rs` 回應，只提供同一磁碟（或同一共用資料夾）裡的 Markdown 與圖片，其餘一律拒絕。因此 `//server/a.png` 這類圖片不會讓 Windows 連往外部伺服器並送出 NTLM 雜湊。頁面另有 CSP，且一律淨化 HTML，不理會設定檔的 `unsafe_html`。
- **連結**：`http`、`https`、`mailto` 交給預設程式；Markdown 在同一視窗開啟；PDF、Office 文件、圖片與純文字用原本的程式開啟；其他檔案（例如 `.exe`、`.lnk`、`.html`）不會開啟。
- **按鍵**：只有檔案總管或桌面在最上層時才向 Windows 註冊接收按鍵（Raw Input），切換到其他程式就取消。它只讀取、不攔截，也不記錄按鍵。
- **資料**：WebView2 以 InPrivate 模式執行，文件內容不會寫入磁碟，也停用會把網址送出檢查的 SmartScreen。改用瀏覽器開啟時例外，會和 `mhtml FILE` 一樣產生暫存頁面。

## 已知限制

- 安裝檔沒有程式碼簽章，從網路下載後第一次執行時，Windows SmartScreen 會顯示警告。
- 與 QuickLook 或 PowerToys Peek 同時使用時，選取 Markdown 後按空白鍵，兩邊都會開啟。
- 只預覽選取項目中的第一個檔案，不支援「開啟檔案」對話方塊。
- 電腦沒有 WebView2 Runtime 時（Windows 11 已內建），改用預設瀏覽器開啟。
