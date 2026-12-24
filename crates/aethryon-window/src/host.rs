use std::cell::RefCell;
use std::mem::size_of_val;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use accesskit::{ActionData, ActionRequest, TreeUpdate};
use accesskit_windows::SubclassingAdapter;
use aethryon_core::config::Config;
use aethryon_platform::{Appearance, system_color};
use aethryon_ui::theme::{BODY, Color, SPACE, Style, Theme};
use aethryon_ui::{
    Action, CAPTION_CLOSE, CAPTION_MAX, CAPTION_MIN, Key, Kind, LINE, Rect, TITLEBAR, TextBuffer,
    Ui,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

use crate::access::{Activation, Requests, WM_ACCESS, tree};
use crate::clipboard;
use crate::render::Renderer;

/// What the host should do after an application handled an event.
#[derive(Debug, PartialEq, Eq)]
pub enum Response {
    Redraw,
    Quit,
}

/// Keys and hotkeys the widgets did not consume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Delete,
    Back,
    Rename,
    Refresh,
    Escape,
    Hotkey(i32),
    /// Ctrl plus an upper-case letter.
    Shortcut(u8),
}

pub trait App {
    fn build(&self, ui: &mut Ui, width: f32, height: f32);
    fn handle(&mut self, action: Action) -> Response;
    /// Right click, in device-independent pixels.
    fn context(&mut self, _x: f32, _y: f32) {}
    /// The native window, once it exists.
    fn attached(&mut self, _window: isize) {}
    /// Timer; return true to redraw.
    fn tick(&mut self) -> bool {
        false
    }
    /// Positive steps scroll towards the end.
    fn scroll(&mut self, _steps: i32) {}
    /// Modifier keys held during the action about to be handled.
    fn modifiers(&mut self, _control: bool, _shift: bool) {}
    /// Return false to refuse closing for now, for example while files are moving.
    fn can_close(&mut self) -> bool {
        true
    }
    fn command(&mut self, _command: Command) -> Response {
        Response::Redraw
    }
    /// A theme forced by the user; `None` follows Windows.
    fn theme(&self) -> Option<Theme> {
        None
    }
}

pub struct Options {
    pub title: String,
    pub width: i32,
    pub height: i32,
    /// Called once, after the first frame has been drawn.
    pub first_frame: Option<Box<dyn FnOnce() -> Response>>,
    /// Docked, borderless, never-activating bar of this height at the bottom.
    pub bar: bool,
    /// Calls [`App::tick`] this often; 0 disables.
    pub tick_ms: u32,
    /// Global hotkeys as (id, virtual key), all with Win+Alt.
    pub hotkeys: &'static [(i32, u16)],
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: "Aethryon".into(),
            width: 760,
            height: 480,
            first_frame: None,
            bar: false,
            tick_ms: 0,
            hotkeys: &[],
        }
    }
}

struct State {
    app: Box<dyn App>,
    ui: Ui,
    title: String,
    bar: bool,
    style: (Style, Option<bool>),
    translucent: bool,
    renderer: Renderer,
    target: Option<ID2D1HwndRenderTarget>,
    adapter: Option<SubclassingAdapter>,
    snapshot: Rc<RefCell<Option<TreeUpdate>>>,
    queue: Arc<Mutex<Vec<ActionRequest>>>,
    surrogate: Option<u16>,
    first_frame: Option<Box<dyn FnOnce() -> Response>>,
}

/// The style and light/dark choice from the settings file.
fn chosen() -> (Style, Option<bool>) {
    let config = aethryon_platform::data_dir()
        .ok()
        .and_then(|d| Config::load(&d.join("aethryon.conf")).ok())
        .map(|c| c.0)
        .unwrap_or_default();
    let dark = match config.get("mode") {
        Some("dark") => Some(true),
        Some("light") => Some(false),
        _ => None,
    };
    (Style::parse(config.get("style").unwrap_or("")), dark)
}

fn system_theme(choice: (Style, Option<bool>)) -> Theme {
    let look = Appearance::query();
    if look.high_contrast {
        let c = |i: SYS_COLOR_INDEX| {
            let (r, g, b) = system_color(i.0);
            Color(r, g, b)
        };
        use windows::Win32::Graphics::Gdi::*;
        Theme::high_contrast(
            c(COLOR_WINDOW),
            c(COLOR_WINDOWTEXT),
            c(COLOR_HIGHLIGHT),
            c(COLOR_HIGHLIGHTTEXT),
        )
    } else {
        choice.0.theme(choice.1.unwrap_or(look.dark))
    }
}

/// Asks Windows for the acrylic backdrop; false where it is not offered (before Windows 11 22H2).
fn backdrop(hwnd: HWND, on: bool) -> bool {
    let kind = if on {
        DWMSBT_TRANSIENTWINDOW
    } else {
        DWMSBT_NONE
    };
    let margin = if on { -1 } else { 0 };
    let margins = MARGINS {
        cxLeftWidth: margin,
        cxRightWidth: margin,
        cyTopHeight: margin,
        cyBottomHeight: margin,
    };
    // SAFETY: live window; the attribute is passed with its true size.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const kind).cast(),
            size_of_val(&kind) as u32,
        )
        .is_ok()
    }
}

fn scale(hwnd: HWND) -> f32 {
    // SAFETY: the window is live while its procedure runs.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

fn client(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: `r` is a live output structure.
    let _ = unsafe { GetClientRect(hwnd, &mut r) };
    r
}

impl State {
    fn rebuild(&mut self, hwnd: HWND) {
        let (r, s) = (client(hwnd), scale(hwnd));
        let mut ui = Ui {
            focus: self.ui.focus,
            hover: self.ui.hover,
            pressed: self.ui.pressed,
            keyboard: self.ui.keyboard,
            ..Ui::default()
        };
        let (width, height) = (r.right as f32 / s, r.bottom as f32 / s);
        if self.bar {
            self.app.build(&mut ui, width, height);
        } else {
            self.app.build(&mut ui, width, height - TITLEBAR);
            ui.frame(&self.title, width);
        }
        ui.settle_focus();
        self.ui = ui;
        *self.snapshot.borrow_mut() = Some(tree(&self.ui, &self.title, s));
        // SAFETY: repaint request for a live window.
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }

    fn paint(&mut self, hwnd: HWND) -> Result<()> {
        let (r, s) = (client(hwnd), scale(hwnd));
        let size = D2D_SIZE_U {
            width: r.right.max(1) as u32,
            height: r.bottom.max(1) as u32,
        };
        let mut theme = self.app.theme().unwrap_or_else(|| system_theme(self.style));
        let wanted = theme.glass && !self.bar;
        if wanted != self.translucent {
            self.translucent = wanted && backdrop(hwnd, true);
            if !wanted {
                backdrop(hwnd, false);
            }
            self.target = None;
        }
        theme.glass = self.translucent;
        if self.target.is_none() {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                dpiX: 96.0 * s,
                dpiY: 96.0 * s,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: if self.translucent {
                        D2D1_ALPHA_MODE_PREMULTIPLIED
                    } else {
                        D2D1_ALPHA_MODE_IGNORE
                    },
                },
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: size,
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            // SAFETY: both structures are fully initialised locals.
            self.target = Some(unsafe {
                self.renderer
                    .d2d
                    .CreateHwndRenderTarget(&props, &hwnd_props)?
            });
        }
        let Some(target) = &self.target else {
            return Ok(());
        };
        // SAFETY: live target. ClearType needs opaque pixels.
        unsafe {
            target.SetTextAntialiasMode(if self.translucent {
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
            } else {
                D2D1_TEXT_ANTIALIAS_MODE_DEFAULT
            });
        }
        let cmds = self
            .ui
            .paint(&theme, r.right as f32 / s, r.bottom as f32 / s);
        // SAFETY: the target is live; `size` is valid.
        let drawn =
            unsafe { target.Resize(&size) }.and_then(|()| self.renderer.draw(target, &cmds));
        if drawn.is_err() {
            self.target = None; // Recreated on the next paint (device loss).
            self.renderer.forget_images();
        }
        drawn
    }

    fn apply(&mut self, hwnd: HWND, action: Option<Action>) {
        if let Some(Action::Activated(id)) = action {
            let message = match id {
                CAPTION_CLOSE => Some((WM_CLOSE, 0)),
                CAPTION_MIN => Some((WM_SYSCOMMAND, SC_MINIMIZE)),
                // SAFETY: query on our own window.
                CAPTION_MAX if unsafe { IsZoomed(hwnd) }.as_bool() => {
                    Some((WM_SYSCOMMAND, SC_RESTORE))
                }
                CAPTION_MAX => Some((WM_SYSCOMMAND, SC_MAXIMIZE)),
                _ => None,
            };
            if let Some((message, wp)) = message {
                // SAFETY: posted, so it runs outside this borrow.
                let _ =
                    unsafe { PostMessageW(Some(hwnd), message, WPARAM(wp as usize), LPARAM(0)) };
                return;
            }
        }
        self.app.modifiers(key_down(VK_CONTROL), key_down(VK_SHIFT));
        if let Some(a) = action
            && self.app.handle(a) == Response::Quit
        {
            // SAFETY: posted, so destruction happens outside this borrow.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        self.rebuild(hwnd);
    }

    fn pointer_text(&mut self, x: f32) -> Option<Action> {
        let w = self.ui.get(self.ui.pressed?)?;
        let Kind::Field(buffer) = &w.kind else {
            return None;
        };
        let r = w.rect.inset(SPACE, 0.0);
        let at = self
            .renderer
            .hit_text(buffer.text(), r, BODY, x - r.x, false)
            .ok()?;
        let mut b: TextBuffer = buffer.clone();
        b.place(at, key_down(VK_SHIFT));
        Some(Action::Edited(w.id, b))
    }

    /// Maps a pointer position in an editor to a line and offset.
    fn pointer_editor(&self, x: f32, y: f32, extend: bool) -> Option<Action> {
        let w = self.ui.get(self.ui.pressed?)?;
        let Kind::Editor(view) = &w.kind else {
            return None;
        };
        let row = ((y - w.rect.y - 4.0) / LINE).max(0.0) as usize;
        let row = row.min(view.lines.len().checked_sub(1)?);
        let left = w.rect.x + SPACE;
        let area = Rect::new(left, 0.0, w.rect.w - 2.0 * SPACE, LINE);
        let text = &view.lines.get(row)?.text;
        let at = self
            .renderer
            .hit_text(text, area, BODY, x - left, true)
            .ok()?;
        Some(Action::Point(w.id, row, at, extend))
    }

    fn command(&mut self, hwnd: HWND, command: Command) {
        if self.app.command(command) == Response::Quit {
            // SAFETY: posted to our own window.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        self.rebuild(hwnd);
    }

    fn key(&mut self, hwnd: HWND, vk: VIRTUAL_KEY) {
        let in_field = self
            .ui
            .focus
            .and_then(|f| self.ui.get(f))
            .is_some_and(|w| matches!(w.kind, Kind::Field(_) | Kind::Editor(_)));
        let modal = self.ui.widgets.iter().any(|w| w.layer > 0);
        let command = match vk {
            VK_F5 => Some(Command::Refresh),
            VK_F2 => Some(Command::Rename),
            VK_DELETE if !in_field => Some(Command::Delete),
            VK_BACK if !in_field => Some(Command::Back),
            VK_ESCAPE if !modal => Some(Command::Escape),
            _ => None,
        };
        if let Some(command) = command {
            self.command(hwnd, command);
            return;
        }
        if matches!(vk, VK_PRIOR | VK_NEXT) {
            self.app.scroll(if vk == VK_NEXT { 10 } else { -10 });
            self.rebuild(hwnd);
            return;
        }
        let ctrl = key_down(VK_CONTROL) && !key_down(VK_MENU);
        let field = self
            .ui
            .focus
            .and_then(|f| self.ui.get(f))
            .and_then(|w| match &w.kind {
                Kind::Field(b) => Some(b.selected().to_string()),
                Kind::Editor(view) => Some(view.selected.clone()),
                _ => None,
            });
        let letter = u8::try_from(vk.0).ok().filter(|c| c.is_ascii_uppercase());
        if ctrl
            && let Some(c) = letter
            && (field.is_none()
                || !matches!(c, b'A' | b'C' | b'X' | b'V')
                // Copy with nothing selected is the program's to use (Ctrl+C in a terminal).
                || (matches!(c, b'C' | b'X') && field.as_deref() == Some("")))
        {
            self.command(hwnd, Command::Shortcut(c));
            return;
        }
        if ctrl
            && letter.is_some()
            && let Some(selected) = field
        {
            let action = match vk.0 as u8 {
                b'A' => self.ui.key(Key::SelectAll, false),
                b'C' | b'X' if !selected.is_empty() => {
                    clipboard::set(hwnd, &selected);
                    if vk.0 as u8 == b'X' {
                        self.ui.insert("")
                    } else {
                        None
                    }
                }
                b'V' => clipboard::get(hwnd).and_then(|t| self.ui.insert(&t)),
                _ => None,
            };
            self.apply(hwnd, action);
            return;
        }
        let key = match vk {
            VK_TAB => Key::Tab,
            VK_RETURN => Key::Enter,
            VK_SPACE => Key::Space,
            VK_ESCAPE => Key::Escape,
            VK_LEFT => Key::Left,
            VK_RIGHT => Key::Right,
            VK_UP => Key::Up,
            VK_DOWN => Key::Down,
            VK_HOME => Key::Home,
            VK_END => Key::End,
            VK_BACK => Key::Backspace,
            VK_DELETE => Key::Delete,
            _ => return,
        };
        let action = self.ui.key(key, key_down(VK_SHIFT));
        self.apply(hwnd, action);
    }

    fn character(&mut self, hwnd: HWND, unit: u16) {
        if (0xD800..0xDC00).contains(&unit) {
            self.surrogate = Some(unit);
            return;
        }
        let units: Vec<u16> = self
            .surrogate
            .take()
            .into_iter()
            .chain(Some(unit))
            .collect();
        if let Ok(s) = String::from_utf16(&units)
            && !s.chars().any(char::is_control)
        {
            let action = self.ui.insert(&s);
            self.apply(hwnd, action);
        }
    }

    fn accessibility(&mut self, hwnd: HWND) {
        let requests: Vec<ActionRequest> = self
            .queue
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        for r in requests {
            let id = r.target_node.0;
            let Some(w) = self.ui.get(id).filter(|w| w.enabled && w.kind.focusable()) else {
                continue;
            };
            let action = match (r.action, r.data, &w.kind) {
                (accesskit::Action::Click, _, Kind::Slider(_) | Kind::Field(_)) => None,
                (accesskit::Action::Click, ..) => Some(Action::Activated(id)),
                (
                    accesskit::Action::SetValue,
                    Some(ActionData::NumericValue(v)),
                    Kind::Slider(_),
                ) => Some(Action::Slid(id, (v / 100.0).clamp(0.0, 1.0) as f32)),
                (accesskit::Action::SetValue, Some(ActionData::Value(v)), Kind::Field(_)) => {
                    let mut b = TextBuffer::default();
                    b.insert(&v);
                    Some(Action::Edited(id, b))
                }
                _ => None,
            };
            self.ui.focus = Some(id);
            self.apply(hwnd, action);
        }
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    // SAFETY: no pointers are involved.
    unsafe { GetKeyState(i32::from(vk.0)) < 0 }
}

fn message(state: &mut State, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    let s = scale(hwnd);
    let x = f32::from(lp.0 as u16 as i16) / s;
    let y = f32::from((lp.0 >> 16) as u16 as i16) / s;
    match msg {
        WM_PAINT => {
            let ok = state.paint(hwnd).is_ok();
            // SAFETY: marks the client area as painted.
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            if ok
                && let Some(done) = state.first_frame.take()
                && done() == Response::Quit
            {
                // SAFETY: posted to our own window.
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
        WM_SIZE | WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => state.rebuild(hwnd),
        WM_DPICHANGED => {
            state.target = None;
            state.renderer.forget_images();
            // SAFETY: for this message `lp` points to the suggested rectangle.
            let r = unsafe { *(lp.0 as *const RECT) };
            // SAFETY: the resulting WM_SIZE re-enters and is rebuilt below.
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER,
                )
            };
            state.rebuild(hwnd);
        }
        WM_LBUTTONDOWN => {
            // SAFETY: capture for our own window.
            unsafe { SetCapture(hwnd) };
            let action = state.ui.pointer_down(x, y);
            let action = state
                .pointer_text(x)
                .or_else(|| state.pointer_editor(x, y, key_down(VK_SHIFT)))
                .or(action);
            state.apply(hwnd, action);
        }
        WM_MOUSEMOVE => {
            let before = state.ui.hover;
            let action = state
                .ui
                .pointer_move(x, y)
                .or_else(|| state.pointer_editor(x, y, true));
            if action.is_some() || state.ui.hover != before {
                state.apply(hwnd, action);
            }
        }
        WM_LBUTTONUP => {
            let action = state.ui.pointer_up(x, y);
            // SAFETY: releases capture taken on button down.
            let _ = unsafe { ReleaseCapture() };
            state.apply(hwnd, action);
        }
        WM_RBUTTONUP => {
            state
                .app
                .context(x, if state.bar { y } else { y - TITLEBAR });
            state.rebuild(hwnd);
        }
        WM_MOUSEWHEEL => {
            let delta = (wp.0 >> 16) as u16 as i16;
            state.app.scroll(-i32::from(delta) / 40);
            state.rebuild(hwnd);
        }
        // Timer 2 picks up a style chosen in Settings.
        WM_TIMER if wp.0 == 2 => {
            let now = chosen();
            if now != state.style {
                state.style = now;
                state.rebuild(hwnd);
            }
        }
        WM_TIMER => {
            if state.app.tick() {
                state.rebuild(hwnd);
            }
        }
        WM_HOTKEY => state.command(hwnd, Command::Hotkey(wp.0 as i32)),
        WM_KEYDOWN => state.key(hwnd, VIRTUAL_KEY(wp.0 as u16)),
        WM_CHAR => state.character(hwnd, wp.0 as u16),
        WM_ACCESS => state.accessibility(hwnd),
        _ => return false,
    }
    true
}

/// Resize edges and the draggable part of the title bar.
fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    let mut at = POINT {
        x: i32::from(lp.0 as u16 as i16),
        y: i32::from((lp.0 >> 16) as u16 as i16),
    };
    // SAFETY: converts a point for our own window.
    let _ = unsafe { ScreenToClient(hwnd, &mut at) };
    let (r, s) = (client(hwnd), scale(hwnd));
    // SAFETY: query on our own window.
    if !unsafe { IsZoomed(hwnd) }.as_bool() {
        let edge = (6.0 * s) as i32;
        let (left, right) = (at.x < edge, at.x >= r.right - edge);
        let (top, bottom) = (at.y < edge, at.y >= r.bottom - edge);
        let code = match (left, right, top, bottom) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, ..) => HTLEFT,
            (_, true, ..) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => 0,
        };
        if code != 0 {
            return code;
        }
    }
    let (x, y) = (at.x as f32 / s, at.y as f32 / s);
    if y < TITLEBAR && x < r.right as f32 / s - 138.0 {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the pointer is either null or the RefCell owned by `run`, which outlives the window.
    let cell =
        unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<State>).as_ref() };
    if msg == WM_DESTROY {
        // SAFETY: ends this thread's message loop.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    if msg == WM_CLOSE
        && let Some(cell) = cell
        && let Ok(mut state) = cell.try_borrow_mut()
        && !state.app.can_close()
    {
        state.rebuild(hwnd);
        return LRESULT(0);
    }
    // The adapter must be removed while the window still exists.
    if msg == WM_CLOSE
        && let Some(cell) = cell
    {
        // Gives the reserved screen strip back; a no-op for ordinary windows.
        aethryon_platform::undock(hwnd.0 as isize);
        let adapter = cell
            .try_borrow_mut()
            .ok()
            .and_then(|mut s| s.adapter.take());
        drop(adapter);
    }
    // Ordinary windows draw their own title bar.
    let framed = cell.is_some_and(|c| c.try_borrow().is_ok_and(|s| !s.bar));
    if framed && msg == WM_NCCALCSIZE && wp.0 != 0 {
        // SAFETY: for this message `lp` points to NCCALCSIZE_PARAMS.
        let params = unsafe { &mut *(lp.0 as *mut NCCALCSIZE_PARAMS) };
        // SAFETY: queries on our own window.
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                // A maximized window extends past the screen by its frame.
                let dpi = GetDpiForWindow(hwnd);
                let edge = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                    + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                let r = &mut params.rgrc[0];
                r.left += edge;
                r.top += edge;
                r.right -= edge;
                r.bottom -= edge;
            }
        }
        return LRESULT(0);
    }
    if framed && msg == WM_NCHITTEST {
        return LRESULT(hit_test(hwnd, lp) as isize);
    }
    let mut handled = false;
    let mut events = None;
    // Re-entrant messages find the state borrowed and fall through to the default.
    if let Some(cell) = cell
        && let Ok(mut state) = cell.try_borrow_mut()
    {
        handled = message(&mut state, hwnd, msg, wp, lp);
        if handled && msg != WM_PAINT {
            let update = state.snapshot.borrow().clone();
            if let (Some(adapter), Some(update)) = (state.adapter.as_mut(), update) {
                events = adapter.update_if_active(|| update);
            }
        }
    }
    // Raised after the borrow ends because it can call back into this procedure.
    if let Some(events) = events {
        events.raise();
    }
    if handled {
        LRESULT(0)
    } else {
        // SAFETY: forwards unmodified arguments.
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }
}

pub fn run(app: Box<dyn App>, options: Options) -> Result<()> {
    aethryon_platform::enable_dpi_awareness();
    let title = HSTRING::from(options.title.as_str());
    // SAFETY: class and window are created with static or live arguments.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("AethryonWindow"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&class);
        // Created hidden: the accessibility adapter must attach before the window shows.
        let (style, extended) = if options.bar {
            (
                WS_POPUP,
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            )
        } else {
            (WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0))
        };
        CreateWindowExW(
            extended,
            w!("AethryonWindow"),
            &title,
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            options.width,
            options.height,
            None,
            None,
            Some(instance),
            None,
        )?
    };
    let snapshot = Rc::new(RefCell::new(None));
    let queue = Arc::new(Mutex::new(Vec::new()));
    let adapter = SubclassingAdapter::new(
        accesskit_windows::HWND(hwnd.0),
        Activation(Rc::clone(&snapshot)),
        Requests {
            queue: Arc::clone(&queue),
            window: hwnd.0 as isize,
        },
    );
    let state = Box::new(RefCell::new(State {
        app,
        ui: Ui::default(),
        title: options.title,
        bar: options.bar,
        style: chosen(),
        translucent: false,
        renderer: Renderer::new()?,
        target: None,
        adapter: Some(adapter),
        snapshot,
        queue,
        surrogate: None,
        first_frame: options.first_frame,
    }));
    state.borrow_mut().rebuild(hwnd);
    // SAFETY: `state` lives until after the loop; the pointer is cleared before it drops.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&raw const *state) as isize);
        let s = scale(hwnd);
        let (w, h) = (
            (options.width as f32 * s) as i32,
            (options.height as f32 * s) as i32,
        );
        if options.bar {
            aethryon_platform::dock_bottom(hwnd.0 as isize, h);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else {
            SetWindowPos(hwnd, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER)?;
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        if let Ok(mut s) = state.try_borrow_mut() {
            s.app.attached(hwnd.0 as isize);
            s.rebuild(hwnd);
        }
        SetTimer(Some(hwnd), 2, 1000, None);
        if options.tick_ms > 0 {
            SetTimer(Some(hwnd), 1, options.tick_ms, None);
        }
        for &(id, key) in options.hotkeys {
            // A combination already taken by another program is simply unavailable.
            let _ = RegisterHotKey(Some(hwnd), id, MOD_WIN | MOD_ALT | MOD_NOREPEAT, key.into());
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    Ok(())
}
