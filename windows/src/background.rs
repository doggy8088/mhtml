//! Space bar previews. A hidden program waits for File Explorer to come to the
//! front and only then asks Windows for key presses; it receives nothing that is
//! typed in any other program. It reads keys and never changes or delays them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN,
    VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use crate::explorer;
use crate::window::{Kind, Reader};

/// Typing a file name in File Explorer jumps to it; a space within this time
/// belongs to that name.
const TYPING: Duration = Duration::from_secs(1);
/// How often an open preview checks whether another file was selected.
const FOLLOW_MS: u32 = 120;
/// A closed preview stays ready this long, then gives its memory back.
const REST_MS: u32 = 2 * 60 * 1000;

struct Background {
    sink: HWND,
    listening: Cell<bool>,
    held: Cell<u16>,
    typed: Cell<Option<Instant>>,
    resting: Cell<bool>,
    preview: RefCell<Option<Rc<Reader>>>,
}

thread_local! {
    static BACKGROUND: RefCell<Option<Rc<Background>>> = const { RefCell::new(None) };
}

pub fn run() -> Result<()> {
    // SAFETY: everything stays on this thread; the mutex lives as long as the
    // process, which is what makes a second copy exit.
    unsafe {
        let _only = CreateMutexW(None, false, w!("mhtml-reader-background"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let class = w!("mhtml-background");
        let instance = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        let sink = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )?;
        let background = Rc::new(Background {
            sink,
            listening: Cell::new(false),
            held: Cell::new(0),
            typed: Cell::new(None),
            resting: Cell::new(false),
            preview: RefCell::new(None),
        });
        BACKGROUND.replace(Some(background.clone()));
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        background.listen_if(explorer::is_explorer(GetForegroundWindow()));
    }
    crate::message_loop();
    Ok(())
}

impl Background {
    fn listen_if(&self, wanted: bool) {
        if self.listening.replace(wanted) == wanted {
            return;
        }
        self.held.set(0);
        let keyboard = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: if wanted {
                RIDEV_INPUTSINK
            } else {
                RIDEV_REMOVE
            },
            hwndTarget: if wanted { self.sink } else { HWND::default() },
        };
        // SAFETY: one valid structure, passed with its size.
        let _ = unsafe { RegisterRawInputDevices(&[keyboard], size_of::<RAWINPUTDEVICE>() as u32) };
    }

    fn key(&self, key: VIRTUAL_KEY, down: bool) {
        if !down {
            self.held.set(0);
            return;
        }
        // Holding a key repeats it.
        if self.held.replace(key.0) == key.0 {
            return;
        }
        let preview = self.preview.borrow().clone().filter(|p| p.is_visible());
        match (key, preview) {
            (VK_SPACE, Some(preview)) if plain_key() && self.in_file_list() => preview.close(),
            (VK_SPACE, None) if plain_key() && !self.typing() && self.in_file_list() => {
                self.preview_selection();
            }
            (VK_ESCAPE | VK_RETURN, Some(preview)) => preview.close(),
            (VIRTUAL_KEY(0x30..=0x5A), _) => self.typed.set(Some(Instant::now())),
            _ => {}
        }
    }

    fn typing(&self) -> bool {
        self.typed.get().is_some_and(|at| at.elapsed() < TYPING)
    }

    fn in_file_list(&self) -> bool {
        // SAFETY: takes no arguments.
        let window = unsafe { GetForegroundWindow() };
        explorer::is_explorer(window) && explorer::in_file_list(window)
    }

    fn preview_selection(&self) {
        // SAFETY: takes no arguments.
        let window = unsafe { GetForegroundWindow() };
        let Some(file) = explorer::selected_markdown(window) else {
            return;
        };
        if self.preview.borrow().is_none() {
            self.preview.replace(Reader::new(Kind::Preview).ok());
        }
        // Opening can show a message box, which lets the timer in.
        let preview = self.preview.borrow().clone();
        if let Some(preview) = preview
            && preview.open(&file).is_ok()
        {
            self.resting.set(false);
            // SAFETY: a timer of this thread's own window.
            unsafe { SetTimer(Some(self.sink), 1, FOLLOW_MS, None) };
        }
    }

    /// Runs on every tick without an open preview: first slows the timer down,
    /// then ends the browser.
    fn rest(&self) {
        // SAFETY: a timer of this thread's own window.
        unsafe {
            if self.resting.replace(true) {
                let _ = KillTimer(Some(self.sink), 1);
                if let Some(preview) = self.preview.take() {
                    preview.discard();
                }
            } else {
                SetTimer(Some(self.sink), 1, REST_MS, None);
            }
        }
    }

    /// Arrow keys and clicks in File Explorer move an open preview along.
    fn tick(&self) {
        let preview = self.preview.borrow().clone();
        let Some(preview) = preview.filter(|preview| preview.is_visible()) else {
            return self.rest();
        };
        // SAFETY: takes no arguments.
        let window = unsafe { GetForegroundWindow() };
        if explorer::is_explorer(window)
            && let Some(file) = explorer::selected_markdown(window)
            && !preview.shows(&file)
            // Asking File Explorer takes a moment; it may be closed by now.
            && preview.is_visible()
        {
            let _ = preview.open(&file);
        }
    }
}

/// No Ctrl, Shift, Alt or Windows key is down.
fn plain_key() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        // SAFETY: reads the state of one key.
        .all(|key| unsafe { GetAsyncKeyState(key.0.into()) } >= 0)
}

fn background() -> Option<Rc<Background>> {
    BACKGROUND.with_borrow(Clone::clone)
}

extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if let Some(background) = background() {
        background.listen_if(explorer::is_explorer(window));
    }
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(background) = background() {
        match message {
            WM_INPUT => {
                if let Some((key, down)) = read_key(lparam) {
                    background.key(key, down);
                }
            }
            WM_TIMER => background.tick(),
            _ => {}
        }
    }
    // SAFETY: passes the message on unchanged, as WM_INPUT requires.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn read_key(lparam: LPARAM) -> Option<(VIRTUAL_KEY, bool)> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: the buffer is a whole RAWINPUT, the largest thing a keyboard sends,
    // and only the keyboard is registered, so `data.keyboard` is the live field.
    unsafe {
        let read = GetRawInputData(
            HRAWINPUT(lparam.0 as _),
            RID_INPUT,
            Some((&raw mut input).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if read == u32::MAX {
            return None;
        }
        let keyboard = input.data.keyboard;
        let down = u32::from(keyboard.Flags) & RI_KEY_BREAK == 0;
        Some((VIRTUAL_KEY(keyboard.VKey), down))
    }
}
