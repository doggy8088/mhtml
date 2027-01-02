//! mhtml for Windows.
//!
//! * `mhtml-reader FILE` opens a Markdown file in its own window.
//! * `mhtml-reader` asks which file to open.
//! * `mhtml-reader --background` previews the file selected in File Explorer when
//!   the space bar is pressed. The installer starts it at sign-in.

#![windows_subsystem = "windows"]

mod background;
mod explorer;
mod page;
mod settings;
mod window;

use std::env;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MB_ICONERROR, MSG, MessageBoxW, TranslateMessage,
};
use windows::core::{HSTRING, Result, w};

use window::{Kind, Reader};

fn main() {
    // SAFETY: first COM call of the thread, which lives as long as the process.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    match env::args_os().nth(1) {
        Some(arg) if arg == "--background" => {
            let _ = background::run();
        }
        Some(file) => read(&PathBuf::from(file)),
        None => {
            if let Ok(file) = ask_for_file() {
                read(&file);
            }
        }
    }
}

fn read(file: &Path) {
    match Reader::new(Kind::Document).and_then(|reader| reader.open(file)) {
        Ok(()) => message_loop(),
        Err(err) => complain(file, &err.message()),
    }
}

fn message_loop() {
    let mut message = MSG::default();
    // SAFETY: the standard loop; GetMessageW returns -1 only for bad arguments.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn ask_for_file() -> Result<PathBuf> {
    // SAFETY: COM is initialized; the returned name is copied before it is freed.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Markdown"),
            pszSpec: w!("*.md;*.markdown;*.mdown;*.mkd;*.mkdn"),
        }])?;
        dialog.Show(None)?;
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string().map(PathBuf::from);
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(path?)
    }
}

fn complain(file: &Path, reason: &str) {
    let text = format!(
        "{}\n{}\n\n{reason}",
        page::say("無法開啟這份文件：", "Could not open this document:"),
        file.display()
    );
    // SAFETY: both strings outlive the call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("mhtml"), MB_ICONERROR) };
}
