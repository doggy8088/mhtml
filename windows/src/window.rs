//! The reader window: a normal title bar around a WebView2 that shows one
//! [`Site`]. The same window serves double-clicked files and previews.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{COLORREF, E_POINTER, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, GetMonitorInfoW, HDC, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

use crate::page::{self, ORIGIN, Site};
use crate::settings;

const CLASS: PCWSTR = w!("mhtml-reader");
/// Drawn by every page: the menu, and the keys that close a window.
const READER_JS: &str = include_str!("reader.js");
/// The first document after signing in can take seconds. The window appears after
/// this time at the latest, still empty, so the click visibly did something.
const PATIENCE_MS: u32 = 400;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// A double-clicked file. Closing the window ends the program.
    Document,
    /// Opened with the space bar; File Explorer keeps the keyboard.
    Preview,
}

pub struct Reader {
    window: Cell<HWND>,
    kind: Kind,
    site: RefCell<Site>,
    /// The address to open, and the file it stands for.
    address: RefCell<String>,
    file: RefCell<PathBuf>,
    browser: RefCell<Option<Browser>>,
    /// The browser was asked for and will open `address` once it is there.
    starting: Cell<bool>,
    /// Waiting for a page before the window appears.
    opening: Cell<bool>,
    /// Moving to another screen, at a size that already fits it.
    placing: Cell<bool>,
    /// Behind the page: what the last document looked like.
    color: Cell<[u8; 3]>,
}

struct Browser {
    controller: ICoreWebView2Controller,
    view: ICoreWebView2,
}

impl Reader {
    pub fn new(kind: Kind) -> Result<Rc<Self>> {
        let reader = Rc::new(Self {
            window: Cell::default(),
            kind,
            site: RefCell::default(),
            address: RefCell::default(),
            file: RefCell::default(),
            browser: RefCell::default(),
            starting: Cell::new(false),
            opening: Cell::new(false),
            placing: Cell::new(false),
            color: Cell::new(settings::color()),
        });
        // SAFETY: the window owns one reference, released in WM_NCDESTROY.
        unsafe {
            let instance = GetModuleHandleW(None)?.into();
            let icon = LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hIcon: icon,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            });
            let owned = Rc::into_raw(reader.clone());
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("mhtml"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                Some(instance),
                Some(owned.cast()),
            )?;
            reader.window.set(window);
        }
        Ok(reader)
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: a stale window handle only makes this false.
        self.opening.get() || unsafe { IsWindowVisible(self.window.get()) }.as_bool()
    }

    pub fn shows(&self, file: &Path) -> bool {
        *self.file.borrow() == file
    }

    /// Opens `file`; the window appears once the page has something to show.
    pub fn open(self: &Rc<Self>, file: &Path) -> Result<()> {
        let (site, address) = Site::of(file)?;
        self.site.replace(site);
        self.file.replace(file.to_path_buf());
        self.address.replace(address);
        // SAFETY: plain calls on a window of this thread.
        unsafe {
            if !IsWindowVisible(self.window.get()).as_bool() {
                self.opening.set(true);
                self.match_title_bar();
                let name = file.file_name().unwrap_or_default();
                SetWindowTextW(self.window.get(), &HSTRING::from(name))?;
                self.place()?;
                SetTimer(Some(self.window.get()), 1, PATIENCE_MS, None);
            }
        }
        if self.browser.borrow().is_some() {
            return self.navigate();
        }
        if !self.starting.get() && self.start_browser().is_err() {
            self.fall_back();
        }
        Ok(())
    }

    pub fn close(&self) {
        self.opening.set(false);
        self.remember_size();
        // SAFETY: plain calls on a window of this thread.
        unsafe {
            match self.kind {
                Kind::Document => {
                    let _ = DestroyWindow(self.window.get());
                }
                Kind::Preview => {
                    let _ = ShowWindow(self.window.get(), SW_HIDE);
                    self.file.replace(PathBuf::new());
                    if let Some(browser) = &*self.browser.borrow() {
                        let _ = browser.controller.SetIsVisible(false);
                    }
                }
            }
        }
    }

    /// Ends a preview window for good, together with its browser.
    pub fn discard(&self) {
        // SAFETY: a window of this thread.
        let _ = unsafe { DestroyWindow(self.window.get()) };
    }

    fn navigate(&self) -> Result<()> {
        if let Some(browser) = &*self.browser.borrow() {
            // SAFETY: the string outlives the call.
            unsafe {
                browser.controller.SetIsVisible(true)?;
                browser
                    .view
                    .Navigate(&HSTRING::from(&*self.address.borrow()))?;
            }
        }
        Ok(())
    }

    /// Without WebView2 the document still opens, in the default browser. Nobody
    /// asked for that, so it stays as isolated as it is here.
    fn fall_back(&self) {
        self.starting.set(false);
        let file = self.file.borrow().clone();
        if !file.as_os_str().is_empty() {
            self.use_default_browser(&file, page::isolated_page(&file));
        }
    }

    fn use_default_browser(&self, file: &Path, html: anyhow::Result<String>) {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let opened = html
            .and_then(|html| mhtml::preview::write_temp(&html, &name))
            .and_then(|page| mhtml::preview::open_in_browser(&page));
        if let Err(err) = opened {
            crate::complain(file, &format!("{err:#}"));
        }
        // Last: for a document this ends the program.
        self.close();
    }

    fn start_browser(self: &Rc<Self>) -> Result<()> {
        self.starting.set(true);
        let data = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
        let data = HSTRING::from(Path::new(&data).join("mhtml").join("WebView2").as_path());
        let reader = self.clone();
        let created = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                let failed = reader.clone();
                let started =
                    result.and_then(|()| reader.create_view(environment.ok_or(E_POINTER)?));
                if started.is_err() {
                    failed.fall_back();
                }
                started
            },
        ));
        // SAFETY: the callback arrives on this thread's message loop.
        unsafe { CreateCoreWebView2EnvironmentWithOptions(None, &data, None, &created) }
    }

    fn create_view(self: Rc<Self>, environment: ICoreWebView2Environment) -> Result<()> {
        // SAFETY: as above; `environment` is kept by the events that need it.
        unsafe {
            let with_options: ICoreWebView2Environment10 = environment.cast()?;
            let options = with_options.CreateCoreWebView2ControllerOptions()?;
            // Nothing about the documents is kept on disk.
            options.SetIsInPrivateModeEnabled(true)?;
            let reader = self.clone();
            let created = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |result, controller| {
                    let started = result.and_then(|()| {
                        reader.set_up_view(&environment, controller.ok_or(E_POINTER)?)
                    });
                    if started.is_err() {
                        reader.fall_back();
                    }
                    started
                },
            ));
            with_options.CreateCoreWebView2ControllerWithOptions(
                self.window.get(),
                &options,
                &created,
            )
        }
    }

    unsafe fn set_up_view(
        self: &Rc<Self>,
        environment: &ICoreWebView2Environment,
        controller: ICoreWebView2Controller,
    ) -> Result<()> {
        unsafe {
            let view = controller.CoreWebView2()?;
            let settings = view.Settings()?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetIsBuiltInErrorPageEnabled(false)?;
            let settings: ICoreWebView2Settings8 = settings.cast()?;
            settings.SetIsGeneralAutofillEnabled(false)?;
            settings.SetIsPasswordAutosaveEnabled(false)?;
            // It would send the addresses, which hold file names, to a server.
            settings.SetIsReputationCheckingRequired(false)?;

            self.answer_requests(environment, &view)?;
            self.follow_links(&view)?;
            self.listen(&view)?;
            self.recover(&view)?;
            if let Some(percent) = settings::zoom() {
                controller.SetZoomFactor(f64::from(percent) / 100.0)?;
            }
            controller.add_ZoomFactorChanged(
                &ZoomFactorChangedEventHandler::create(Box::new(|controller, _| {
                    let mut zoom = 1.0;
                    controller.ok_or(E_POINTER)?.ZoomFactor(&mut zoom)?;
                    settings::set_zoom((zoom * 100.0).round() as u32);
                    Ok(())
                })),
                &mut 0,
            )?;

            let [r, g, b] = self.color.get();
            controller
                .cast::<ICoreWebView2Controller2>()?
                .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: r,
                    G: g,
                    B: b,
                })?;
            let script = READER_JS.replace(
                "$PREVIEW",
                match self.kind {
                    Kind::Document => "false",
                    Kind::Preview => "true",
                },
            );
            // Only now is the browser complete: no page may load before its script.
            let reader = self.clone();
            let browser = Browser {
                controller,
                view: view.clone(),
            };
            view.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(script),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                    move |result, _| {
                        reader.starting.set(false);
                        reader.browser.replace(Some(browser));
                        reader.fit_view();
                        reader.take_keyboard();
                        result.and_then(|()| reader.navigate())
                    },
                )),
            )
        }
    }

    /// Every request ends here: a document, an image near it, or a refusal.
    unsafe fn answer_requests(
        self: &Rc<Self>,
        environment: &ICoreWebView2Environment,
        view: &ICoreWebView2,
    ) -> Result<()> {
        let reader = Rc::downgrade(self);
        let environment = environment.clone();
        unsafe {
            view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            view.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let request = args.Request()?;
                    let url = take(|url| request.Uri(url))?;
                    let found = upgrade(&reader)?.site.borrow().respond(&url);
                    let response = match found {
                        Some((body, media_type)) => environment.CreateWebResourceResponse(
                            SHCreateMemStream(Some(&body)).as_ref(),
                            200,
                            w!("OK"),
                            &HSTRING::from(format!(
                                "Content-Type: {media_type}\r\nCache-Control: no-store"
                            )),
                        ),
                        None => environment.CreateWebResourceResponse(
                            None,
                            404,
                            w!("Not Found"),
                            w!(""),
                        ),
                    };
                    args.SetResponse(&response?)
                })),
                &mut 0,
            )
        }
    }

    unsafe fn follow_links(self: &Rc<Self>, view: &ICoreWebView2) -> Result<()> {
        unsafe {
            let reader = Rc::downgrade(self);
            view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let url = take(|url| args.Uri(url))?;
                    let reader = upgrade(&reader)?;
                    let target = reader.site.borrow().path(&url);
                    if target.as_deref().is_some_and(page::is_markdown) {
                        return Ok(());
                    }
                    args.SetCancel(true)?;
                    let mut clicked = BOOL::default();
                    args.IsUserInitiated(&mut clicked)?;
                    if clicked.as_bool() {
                        reader.open_elsewhere(&url, target);
                    }
                    Ok(())
                })),
                &mut 0,
            )?;
            let reader = Rc::downgrade(self);
            view.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |view, args| {
                    let args = args.ok_or(E_POINTER)?;
                    args.SetHandled(true)?;
                    let url = take(|url| args.Uri(url))?;
                    let reader = upgrade(&reader)?;
                    let target = reader.site.borrow().path(&url);
                    if target.as_deref().is_some_and(page::is_markdown) {
                        return view.ok_or(E_POINTER)?.Navigate(&HSTRING::from(url));
                    }
                    let mut clicked = BOOL::default();
                    args.IsUserInitiated(&mut clicked)?;
                    if clicked.as_bool() {
                        reader.open_elsewhere(&url, target);
                    }
                    Ok(())
                })),
                &mut 0,
            )
        }
    }

    /// Web pages open in the browser, other documents in their own program, and a
    /// Markdown file dropped on the window here. Everything else stays closed.
    fn open_elsewhere(self: &Rc<Self>, url: &str, target: Option<PathBuf>) {
        let scheme = url.split(':').next().unwrap_or_default();
        match (scheme, target) {
            (_, Some(file)) if page::is_document(&file) && file.is_file() => {
                launch(&HSTRING::from(plain(&file).as_path()));
            }
            ("http" | "https" | "mailto", None) => launch(&HSTRING::from(url)),
            ("file", None) => {
                let dropped = url::Url::parse(url)
                    .ok()
                    .and_then(|u| u.to_file_path().ok());
                if let Some(file) = dropped.filter(|file| page::is_markdown(file)) {
                    let _ = self.open(&file);
                }
            }
            _ => {}
        }
    }

    /// The background program runs for weeks; a browser that crashed or was
    /// stopped meanwhile is started again.
    unsafe fn recover(self: &Rc<Self>, view: &ICoreWebView2) -> Result<()> {
        let reader = Rc::downgrade(self);
        unsafe {
            view.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |view, args| {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    args.ok_or(E_POINTER)?.ProcessFailedKind(&mut kind)?;
                    match kind {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                            let reader = upgrade(&reader)?;
                            reader.browser.take();
                            if reader.is_visible() && !reader.starting.get() {
                                reader.start_browser()?;
                            }
                            Ok(())
                        }
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                            view.ok_or(E_POINTER)?.Reload()
                        }
                        _ => Ok(()),
                    }
                })),
                &mut 0,
            )
        }
    }

    unsafe fn listen(self: &Rc<Self>, view: &ICoreWebView2) -> Result<()> {
        unsafe {
            let reader = Rc::downgrade(self);
            view.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(E_POINTER)?;
                    let source = take(|url| args.Source(url))?;
                    if !source.starts_with(ORIGIN) {
                        return Ok(());
                    }
                    let message = take(|text| args.TryGetWebMessageAsString(text))?;
                    upgrade(&reader)?.obey(&message);
                    Ok(())
                })),
                &mut 0,
            )?;
            let reader = Rc::downgrade(self);
            view.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                    upgrade(&reader)?.show_title()
                })),
                &mut 0,
            )
        }
    }

    /// "Title - file.md", or the file name alone when the title says the same.
    fn show_title(&self) -> Result<()> {
        let Some(view) = self.browser.borrow().as_ref().map(|b| b.view.clone()) else {
            return Ok(());
        };
        // SAFETY: plain calls on objects of this thread.
        unsafe {
            let title = take(|title| view.DocumentTitle(title))?;
            let url = take(|url| view.Source(url))?;
            let file = self.site.borrow().path(&url).unwrap_or_default();
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let title = match file.file_stem() {
                Some(stem) if stem.to_string_lossy() != title => format!("{title} - {name}"),
                _ => name.into_owned(),
            };
            SetWindowTextW(self.window.get(), &HSTRING::from(title))
        }
    }

    /// Requests from `reader.js`.
    fn obey(self: &Rc<Self>, message: &str) {
        let (command, rest) = message.split_once(' ').unwrap_or((message, ""));
        match command {
            "ready" => {
                let mut channels = rest.split(' ').filter_map(|part| part.parse().ok());
                if let (Some(r), Some(g), Some(b)) =
                    (channels.next(), channels.next(), channels.next())
                {
                    self.color.set([r, g, b]);
                    settings::set_color([r, g, b]);
                    self.match_title_bar();
                }
                let _ = self.show_title();
                self.reveal();
            }
            "theme" => {
                if let Err(err) = settings::set_theme(rest) {
                    crate::complain(&self.file.borrow(), &format!("{err:#}"));
                } else if let Some(browser) = &*self.browser.borrow() {
                    // SAFETY: plain call.
                    let _ = unsafe { browser.view.Reload() };
                }
            }
            "browser" => {
                let url = self.browser.borrow().as_ref().and_then(|browser| {
                    // SAFETY: plain call.
                    take(|url| unsafe { browser.view.Source(url) }).ok()
                });
                let file = url.and_then(|url| self.site.borrow().path(&url));
                if let Some(file) = file.map(|file| plain(&file)) {
                    self.use_default_browser(&file, page::browser_page(&file));
                }
            }
            "close" => self.close(),
            _ => {}
        }
    }

    /// Gives the title bar the page's background (Windows 11), or at least its
    /// light or dark version (Windows 10).
    fn match_title_bar(&self) {
        let [r, g, b] = self.color.get();
        let luminance = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
        let dark = luminance < 128;
        let text = if dark { 0x00F3_F3F3 } else { 0x0020_2020 };
        let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
            // SAFETY: all three attributes are 32-bit values.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    self.window.get(),
                    attribute,
                    (&raw const value).cast(),
                    size_of::<u32>() as u32,
                )
            };
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL::from(dark).0 as u32);
        set(
            DWMWA_CAPTION_COLOR,
            COLORREF(u32::from_le_bytes([r, g, b, 0])).0,
        );
        set(DWMWA_TEXT_COLOR, text);
    }

    fn reveal(&self) {
        if !self.opening.replace(false) {
            return;
        }
        let window = self.window.get();
        // SAFETY: plain calls on a window of this thread.
        unsafe {
            match self.kind {
                Kind::Document => {
                    let _ = ShowWindow(window, SW_SHOW);
                    let _ = SetForegroundWindow(window);
                }
                Kind::Preview => {
                    if IsIconic(window).as_bool() {
                        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                    }
                    // In front of File Explorer without taking the keyboard.
                    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                    for layer in [HWND_TOPMOST, HWND_NOTOPMOST] {
                        let _ = SetWindowPos(window, Some(layer), 0, 0, 0, 0, flags);
                    }
                }
            }
        }
    }

    /// Centers the window on the screen in use, at the size it last had.
    unsafe fn place(&self) -> Result<()> {
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST);
            let (area, scale) = screen(monitor);
            let (width, height) = settings::size(self.kind).unwrap_or((1040, 860));
            let width = (width as f64 * scale) as i32;
            let height = (height as f64 * scale) as i32;
            let width = width.min(area.right - area.left);
            let height = height.min(area.bottom - area.top);
            // Windows opened one after another must not hide each other.
            let step = (others(self.window.get()) % 6) * (32.0 * scale) as i32;
            let x =
                (area.left + (area.right - area.left - width) / 2 + step).min(area.right - width);
            let y =
                (area.top + (area.bottom - area.top - height) / 2 + step).min(area.bottom - height);
            self.placing.set(true);
            let placed = SetWindowPos(
                self.window.get(),
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            self.placing.set(false);
            placed
        }
    }

    fn remember_size(&self) {
        let window = self.window.get();
        // SAFETY: plain calls on a window of this thread.
        unsafe {
            let mut frame = RECT::default();
            let normal = !IsZoomed(window).as_bool() && !IsIconic(window).as_bool();
            if normal
                && IsWindowVisible(window).as_bool()
                && GetWindowRect(window, &mut frame).is_ok()
            {
                let scale = f64::from(GetDpiForWindow(window)) / 96.0;
                let size = |pixels: i32| (f64::from(pixels) / scale).round() as u32;
                settings::set_size(
                    self.kind,
                    (
                        size(frame.right - frame.left),
                        size(frame.bottom - frame.top),
                    ),
                );
            }
        }
    }

    /// Passes the keyboard on to the page, if this window has it. That can happen
    /// before there is a page.
    fn take_keyboard(&self) {
        // SAFETY: plain calls on a window of this thread.
        unsafe {
            if let Some(browser) = &*self.browser.borrow()
                && GetFocus() == self.window.get()
            {
                let _ = browser
                    .controller
                    .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
    }

    fn fit_view(&self) {
        if let Some(browser) = &*self.browser.borrow() {
            let mut area = RECT::default();
            // SAFETY: plain calls on a window of this thread.
            unsafe {
                let _ = GetClientRect(self.window.get(), &mut area);
                let _ = browser.controller.SetBounds(area);
            }
        }
    }

    /// Returns `None` for messages Windows should handle.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let controller = || {
            let browser = self.browser.borrow();
            browser.as_ref().map(|browser| browser.controller.clone())
        };
        // SAFETY: parameters are used as documented for each message.
        unsafe {
            match message {
                WM_SIZE => {
                    if let Some(controller) = controller() {
                        let minimized = wparam.0 as u32 == SIZE_MINIMIZED;
                        let _ = controller.SetIsVisible(!minimized);
                    }
                    self.fit_view();
                }
                WM_MOVE => {
                    if let Some(controller) = controller() {
                        let _ = controller.NotifyParentWindowPositionChanged();
                    }
                }
                WM_SETFOCUS => self.take_keyboard(),
                WM_GETMINMAXINFO => {
                    let scale = GetDpiForWindow(self.window.get()).max(96) as i32;
                    let info = &mut *(lparam.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize = POINT {
                        x: 380 * scale / 96,
                        y: 320 * scale / 96,
                    };
                }
                WM_TIMER => {
                    let _ = KillTimer(Some(self.window.get()), 1);
                    self.reveal();
                }
                WM_ERASEBKGND => {
                    let mut area = RECT::default();
                    let _ = GetClientRect(self.window.get(), &mut area);
                    let [r, g, b] = self.color.get();
                    let brush = CreateSolidBrush(COLORREF(u32::from_le_bytes([r, g, b, 0])));
                    FillRect(HDC(wparam.0 as _), &area, brush);
                    let _ = DeleteObject(brush.into());
                    return Some(LRESULT(1));
                }
                WM_DPICHANGED if self.placing.get() => {}
                WM_DPICHANGED => {
                    let frame = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        self.window.get(),
                        None,
                        frame.left,
                        frame.top,
                        frame.right - frame.left,
                        frame.bottom - frame.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                WM_CLOSE => self.close(),
                WM_DESTROY => {
                    if let Some(browser) = self.browser.take() {
                        let _ = browser.controller.Close();
                    }
                    if self.kind == Kind::Document {
                        PostQuitMessage(0);
                    }
                }
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the pointer comes from `Rc::into_raw` in `Reader::new` and is valid
    // until WM_NCDESTROY, the last message of a window. A message may destroy the
    // window, so each one holds a reference of its own.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let reader = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Reader;
        if reader.is_null() {
            return DefWindowProcW(window, message, wparam, lparam);
        }
        if message == WM_NCDESTROY {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            drop(Rc::from_raw(reader));
        } else {
            Rc::increment_strong_count(reader);
            if let Some(result) = Rc::from_raw(reader).handle(message, wparam, lparam) {
                return result;
            }
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

fn upgrade(reader: &Weak<Reader>) -> Result<Rc<Reader>> {
    reader.upgrade().ok_or(E_POINTER.into())
}

/// Calls a WebView2 getter that returns a string to be freed.
fn take(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut text = PWSTR::null();
    get(&mut text)?;
    Ok(take_pwstr(text))
}

fn launch(target: &HSTRING) {
    // SAFETY: the string outlives the call.
    unsafe { ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL) };
}

/// Without the `\\?\` prefix, which many programs do not accept.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => PathBuf::from(format!(r"\\{share}")),
        None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)),
    }
}

/// The usable area of a screen in pixels, and its scale.
unsafe fn screen(monitor: HMONITOR) -> (RECT, f64) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut x, mut y) = (96, 96);
    // SAFETY: both structures are valid for writing.
    unsafe {
        let _ = GetMonitorInfoW(monitor, &mut info);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (info.rcWork, f64::from(x) / 96.0)
}

/// How many other reader windows are open, in any process.
unsafe fn others(own: HWND) -> i32 {
    let mut count = 0;
    let mut last = None;
    // SAFETY: a window that closes meanwhile only ends the search early.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, CLASS, None) {
            if window != own && IsWindowVisible(window).as_bool() {
                count += 1;
            }
            last = Some(window);
        }
    }
    count
}
