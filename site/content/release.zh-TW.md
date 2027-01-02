---
title: 0.9.0 發布說明
author: mhtml
date: 2027-01-02
---

# 0.9.0 發布說明

這一版新增 macOS Quick Look 預覽擴充功能、免 `sudo` 的通用 `.pkg` 安裝包，以及支援四大瀏覽器的 Markdown 閱讀器擴充功能。

> [!TIP]
> 這個頁面就是由這份 Markdown 轉出來的。

## macOS Quick Look 與通用安裝包

在 macOS 13+（Apple Silicon 與 Intel）下載 `mhtml-macos-universal.pkg` 雙擊安裝，即可一次裝好 CLI 與 Quick Look 擴充功能；也可以先裝 CLI 再執行以下指令：

```sh
mhtml install-quicklook    # 安裝、註冊並同步內建主題
mhtml quicklook-status     # 查看版本、主題與啟用狀態
mhtml uninstall-quicklook  # 解除註冊並移除 App
```

- 在 Finder 選取 `.md` 檔案按空白鍵直接閱讀完整排版內容，不開啟瀏覽器，也保留原本的雙擊預設程式。
- 切換內建主題（例如 `mhtml config theme airmail`）會自動同步至 Quick Look。
- 所有正式安裝包均經 Developer ID 簽署、Apple 公證並附帶 SHA-256 校驗檔。

## 四大瀏覽器擴充功能

提供 Safari、Chrome、Edge 與 Firefox 的 Markdown 閱讀器擴充功能，可快速切換閱讀主題、依閱讀模式複製 HTML 或 Markdown 原文，並提供完整隱私權說明頁面。

## 官網下載入口

官網新增 `/quicklook/`、`/en/quicklook/`、`/extension/` 與 `/extension/privacy/`，並提供 `mhtml-macos-universal.pkg` 的直接下載連結。
