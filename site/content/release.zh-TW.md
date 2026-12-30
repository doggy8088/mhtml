---
title: 0.8.0 發布說明
author: mhtml
date: 2026-12-30
---

# 0.8.0 發布說明

這一版新增 `mhtml config`，可以直接查看和修改 mhtml 的設定，不必手動編輯 TOML 檔。

> [!TIP]
> 這個頁面就是由這份 Markdown 轉出來的。

## 直接管理設定

```sh
mhtml config                         # 列出目前設定與預設值
mhtml config theme airmail          # 設定主題
mhtml config --unset theme          # 移除設定，回到內建預設
```

寫入時會保留設定檔註解；設定檔不存在時會先建立範本。鍵名、主題與 CSS 值會在寫入前驗證，避免錯誤值破壞設定檔。`--config` 與 `--no-config` 也可以放在子命令前後。

## 函式庫與瀏覽器版

Rust 函式庫可以在 `default-features = false` 時編譯成 WebAssembly。官方網站也提供瀏覽器試用，轉換內容留在本機瀏覽器，不會上傳。

## 輸入與輸出保護

- 輸出檔名若是 Markdown 檔，mhtml 會拒絕寫入，避免覆蓋原始文件。
- 內嵌 CSS 的頁面只記錄 CSS 檔名，不會把本機路徑或使用者名稱放進輸出。
- macOS 的空 stdin 不會再被誤判成有輸入內容。

## 立即試用

```sh
mhtml notes.md notes.html --theme airmail
```
