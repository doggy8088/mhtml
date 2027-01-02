//! What is selected in the File Explorer window (or on the desktop) in front.

use std::path::PathBuf;

use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IServiceProvider};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    IFolderView2, IShellBrowser, IShellWindows, SID_STopLevelBrowser, SIGDN_FILESYSPATH,
    SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GUITHREADINFO, GetClassNameW, GetGUIThreadInfo, GetParent,
    GetWindowThreadProcessId,
};
use windows::core::{Interface, Result, w};

use crate::page::is_markdown;

pub fn is_explorer(window: HWND) -> bool {
    class_is(window, &["CabinetWClass"]) || is_desktop(window)
}

fn is_desktop(window: HWND) -> bool {
    class_is(window, &["Progman", "WorkerW"])
}

fn class_is(window: HWND, names: &[&str]) -> bool {
    let mut class = [0; 64];
    // SAFETY: an invalid window handle makes the call return 0.
    let len = unsafe { GetClassNameW(window, &mut class) } as usize;
    let class = String::from_utf16_lossy(&class[..len]);
    names.contains(&class.as_str())
}

/// True when keys go to the list of files, not to a name being edited, the
/// search box, the address bar or the folder tree.
pub fn in_file_list(window: HWND) -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid structure with its size set.
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        GetGUIThreadInfo(thread, &mut info).is_ok()
            && info.hwndCaret.is_invalid()
            && GetParent(info.hwndFocus).is_ok_and(|view| class_is(view, &["SHELLDLL_DefView"]))
    }
}

/// The selected Markdown file, when it is the first selected item.
pub fn selected_markdown(window: HWND) -> Option<PathBuf> {
    // SAFETY: COM is initialized on this thread.
    let path = unsafe { selected_path(window) }.ok()?;
    is_markdown(&path).then_some(path)
}

unsafe fn selected_path(window: HWND) -> Result<PathBuf> {
    unsafe {
        let view: IFolderView2 = shell_browser(window)?.QueryActiveShellView()?.cast()?;
        let item = view.GetSelection(false)?.GetItemAt(0)?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string().map(PathBuf::from);
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(path?)
    }
}

unsafe fn shell_browser(window: HWND) -> Result<IShellBrowser> {
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        if is_desktop(window) {
            let mut handle = 0;
            let none = VARIANT::default();
            let desktop = shell.FindWindowSW(
                &VARIANT::from(0),
                &none,
                SWC_DESKTOP,
                &mut handle,
                SWFO_NEEDDISPATCH,
            )?;
            return desktop
                .cast::<IServiceProvider>()?
                .QueryService(&SID_STopLevelBrowser);
        }
        // Every tab is listed as a window of its own; the tab in front is the
        // first child of its class.
        let tab =
            FindWindowExW(Some(window), None, w!("ShellTabWindowClass"), None).unwrap_or(window);
        for index in 0..shell.Count()? {
            // A window that is closing can fail here; the others still count.
            let browser = shell
                .Item(&VARIANT::from(index))
                .and_then(|item| item.cast::<IServiceProvider>())
                .and_then(|item| item.QueryService::<IShellBrowser>(&SID_STopLevelBrowser));
            if let Ok(browser) = browser
                && browser.GetWindow()? == tab
            {
                return Ok(browser);
            }
        }
    }
    Err(E_FAIL.into())
}
