//! Widget list, focus, input handling and painting.
use crate::theme::{BODY, Color, IconStyle, RADIUS, SMALL, SPACE, TITLE, Theme, Tint};
use crate::{Align, Cmd, Icon, Rect, TextBuffer};

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Heading,
    Label,
    Button {
        primary: bool,
        danger: bool,
    },
    Checkbox(bool),
    Switch(bool),
    Radio(bool),
    /// 0.0 to 1.0
    Slider(f32),
    Progress(f32),
    Field(TextBuffer),
    Tab {
        selected: bool,
        icon: Icon,
    },
    Item {
        selected: bool,
    },
    MenuItem,
    Card,
    Dialog,
    Toast,
    Image(std::path::PathBuf),
    /// Samples from 0.0 to 1.0, oldest first.
    Graph(Vec<f32>),
    Editor(Box<EditorView>),
    /// Sidebar entry with a coloured icon.
    Nav {
        selected: bool,
        icon: Icon,
        tint: Tint,
    },
    /// Toolbar button: an icon, optionally with its label.
    Tool {
        icon: Icon,
        text: bool,
    },
    Key(KeyStyle),
    /// Large result with the previous expression above it.
    Display(String),
    Header(Vec<Cell>),
    Row(Box<RowData>),
    /// Large launcher entry.
    Tile {
        icon: Icon,
        tint: Tint,
    },
    Title,
    Caption(Icon),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStyle {
    Digit,
    Operator,
    Clear,
    Equals,
}

/// A right-aligned table column.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub width: f32,
    /// Shades the cell by load, 0 to 1.
    pub heat: Option<f32>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct RowData {
    pub selected: bool,
    pub icon: Option<(Icon, Tint)>,
    pub cells: Vec<Cell>,
}

pub const TITLEBAR: f32 = 40.0;
pub const CAPTION_CLOSE: u64 = u64::MAX;
pub const CAPTION_MAX: u64 = u64::MAX - 1;
pub const CAPTION_MIN: u64 = u64::MAX - 2;
const CAPTION_TITLE: u64 = u64::MAX - 3;

/// The visible part of a multi-line editor.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct EditorView {
    pub lines: Vec<EditorLine>,
    /// Selected text, for the clipboard.
    pub selected: String,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct EditorLine {
    pub text: String,
    pub caret: Option<usize>,
    pub marked: (usize, usize),
}

pub const LINE: f32 = 20.0;

impl Kind {
    pub fn focusable(&self) -> bool {
        !matches!(
            self,
            Self::Heading
                | Self::Label
                | Self::Progress(_)
                | Self::Card
                | Self::Dialog
                | Self::Toast
                | Self::Image(_)
                | Self::Graph(_)
                | Self::Display(_)
                | Self::Header(_)
                | Self::Title
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    pub id: u64,
    pub kind: Kind,
    pub label: String,
    pub rect: Rect,
    pub enabled: bool,
    /// Only the highest layer (menus, dialogs) receives input.
    pub layer: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Activated(u64),
    Slid(u64, f32),
    Edited(u64, TextBuffer),
    /// Escape or an outside click while a menu or dialog is open.
    Dismiss,
    /// Navigation or editing key in an editor; the flag is Shift.
    Key(u64, Key, bool),
    /// Text typed or pasted into an editor.
    Typed(u64, String),
    /// Pointer placed in an editor: visible line, byte offset, extend the selection.
    Point(u64, usize, usize, bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    SelectAll,
}

#[derive(Debug, Default)]
pub struct Ui {
    pub widgets: Vec<Widget>,
    pub focus: Option<u64>,
    pub hover: Option<u64>,
    pub pressed: Option<u64>,
    /// Focus is drawn once the keyboard has been used.
    pub keyboard: bool,
}

impl Ui {
    pub fn add(&mut self, id: u64, kind: Kind, label: &str, rect: Rect) -> &mut Widget {
        let index = self.widgets.len();
        self.widgets.push(Widget {
            id,
            kind,
            label: label.into(),
            rect,
            enabled: true,
            layer: 0,
        });
        &mut self.widgets[index]
    }

    pub fn get(&self, id: u64) -> Option<&Widget> {
        self.widgets.iter().find(|w| w.id == id)
    }

    fn top(&self) -> u8 {
        self.widgets.iter().map(|w| w.layer).max().unwrap_or(0)
    }

    fn reachable(&self) -> Vec<u64> {
        let top = self.top();
        self.widgets
            .iter()
            .filter(|w| {
                w.layer == top
                    && w.enabled
                    && w.kind.focusable()
                    && !matches!(w.kind, Kind::Caption(_))
            })
            .map(|w| w.id)
            .collect()
    }

    /// Call after rebuilding: keeps focus on something that still accepts input.
    pub fn settle_focus(&mut self) {
        let ids = self.reachable();
        if !self.focus.is_some_and(|f| ids.contains(&f)) {
            self.focus = ids.first().copied();
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Option<u64> {
        let top = self.top();
        self.widgets
            .iter()
            .rev()
            .find(|w| {
                (w.layer == top || matches!(w.kind, Kind::Caption(_)))
                    && w.enabled
                    && w.kind.focusable()
                    && w.rect.contains(x, y)
            })
            .map(|w| w.id)
    }

    fn slide(&self, id: u64, x: f32) -> Option<Action> {
        let w = self.get(id).filter(|w| matches!(w.kind, Kind::Slider(_)))?;
        let track = w.rect.inset(SPACE, 0.0);
        Some(Action::Slid(id, ((x - track.x) / track.w).clamp(0.0, 1.0)))
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> Option<Action> {
        self.keyboard = false;
        self.pressed = self.at(x, y);
        match self.pressed {
            Some(id) => {
                self.focus = Some(id);
                self.slide(id, x)
            }
            None => {
                let top = self.top();
                let inside = self
                    .widgets
                    .iter()
                    .any(|w| w.layer == top && w.rect.contains(x, y));
                (top > 0 && !inside).then_some(Action::Dismiss)
            }
        }
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> Option<Action> {
        self.hover = self.at(x, y);
        self.pressed.and_then(|id| self.slide(id, x))
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) -> Option<Action> {
        let pressed = self.pressed.take()?;
        let w = self.get(pressed)?;
        let click = self.at(x, y) == Some(pressed)
            && !matches!(w.kind, Kind::Slider(_) | Kind::Field(_) | Kind::Editor(_));
        click.then_some(Action::Activated(pressed))
    }

    fn move_focus(&mut self, step: isize) {
        let ids = self.reachable();
        if ids.is_empty() {
            return;
        }
        let len = ids.len() as isize;
        let next = match self.focus.and_then(|f| ids.iter().position(|&i| i == f)) {
            Some(i) => (i as isize + step).rem_euclid(len),
            None => 0,
        };
        self.focus = Some(ids[next as usize]);
    }

    pub fn key(&mut self, key: Key, shift: bool) -> Option<Action> {
        self.keyboard = true;
        let editing = self
            .focus
            .and_then(|f| self.get(f))
            .is_some_and(|w| matches!(w.kind, Kind::Editor(_)));
        match key {
            Key::Tab if !editing || shift => {
                self.move_focus(if shift { -1 } else { 1 });
                return None;
            }
            Key::Escape => return (self.top() > 0).then_some(Action::Dismiss),
            _ => {}
        }
        let id = self.focus?;
        let w = self.widgets.iter().find(|w| w.id == id && w.enabled)?;
        match (&w.kind, key) {
            // Tab types spaces; Shift+Tab leaves the editor.
            (Kind::Editor(_), Key::Tab) => Some(Action::Typed(id, "    ".into())),
            (Kind::Editor(_), _) => Some(Action::Key(id, key, shift)),
            (Kind::Field(buffer), _) => {
                let mut b = buffer.clone();
                match key {
                    Key::Left => b.step(false, shift),
                    Key::Right => b.step(true, shift),
                    Key::Home => b.place(0, shift),
                    Key::End => b.place(usize::MAX, shift),
                    Key::Backspace => b.delete(false),
                    Key::Delete => b.delete(true),
                    Key::SelectAll => b.select_all(),
                    Key::Enter => return Some(Action::Activated(id)),
                    _ => return None,
                }
                Some(Action::Edited(id, b))
            }
            (Kind::Slider(v), Key::Left | Key::Down) => Some(Action::Slid(id, (v - 0.05).max(0.0))),
            (Kind::Slider(v), Key::Right | Key::Up) => Some(Action::Slid(id, (v + 0.05).min(1.0))),
            (Kind::Slider(_), Key::Home) => Some(Action::Slid(id, 0.0)),
            (Kind::Slider(_), Key::End) => Some(Action::Slid(id, 1.0)),
            (Kind::Slider(_), _) => None,
            (_, Key::Enter | Key::Space) => Some(Action::Activated(id)),
            (_, Key::Up) => {
                self.move_focus(-1);
                None
            }
            (_, Key::Down) => {
                self.move_focus(1);
                None
            }
            _ => None,
        }
    }

    /// Typed or pasted text for the focused field.
    pub fn insert(&mut self, s: &str) -> Option<Action> {
        let w = self.get(self.focus?)?;
        if matches!(w.kind, Kind::Editor(_)) {
            return Some(Action::Typed(w.id, s.into()));
        }
        let Kind::Field(buffer) = &w.kind else {
            return None;
        };
        let mut b = buffer.clone();
        b.insert(s);
        Some(Action::Edited(w.id, b))
    }

    /// Adds a title bar with window buttons and moves the content below it.
    pub fn frame(&mut self, title: &str, width: f32) {
        for w in &mut self.widgets {
            w.rect.y += TITLEBAR;
        }
        let buttons = [
            (CAPTION_MIN, Icon::Minimize, "Minimize"),
            (CAPTION_MAX, Icon::Maximize, "Maximize"),
            (CAPTION_CLOSE, Icon::Close, "Close window"),
        ];
        self.add(
            CAPTION_TITLE,
            Kind::Title,
            title,
            Rect::new(0.0, 0.0, width - 138.0, TITLEBAR),
        );
        for (i, (id, icon, label)) in buttons.into_iter().enumerate() {
            let r = Rect::new(width - 138.0 + i as f32 * 46.0, 0.0, 46.0, TITLEBAR);
            self.add(id, Kind::Caption(icon), label, r);
        }
    }

    pub fn paint(&self, t: &Theme, width: f32, height: f32) -> Vec<Cmd> {
        let whole = Rect::new(0.0, 0.0, width, height);
        let mut out = vec![if t.glass {
            Cmd::Glass {
                rect: whole,
                radius: 0.0,
                color: t.background,
                alpha: 0.62,
            }
        } else {
            Cmd::Fill {
                rect: whole,
                radius: 0.0,
                color: t.background,
            }
        }];
        let mut order: Vec<&Widget> = self.widgets.iter().collect();
        order.sort_by_key(|w| w.layer);
        for w in order {
            self.paint_widget(t, w, &mut out);
        }
        out
    }

    fn paint_widget(&self, t: &Theme, w: &Widget, out: &mut Vec<Cmd>) {
        let r = w.rect;
        let hot = w.enabled && (self.hover == Some(w.id) || self.pressed == Some(w.id));
        let focused = self.focus == Some(w.id);
        let ink = if w.enabled { t.text } else { t.muted };
        let mut p = Painter {
            out,
            icons: t.icons,
            glass: t.glass.then_some(t.surface),
            backdrop: t.surface,
        };
        // Larger surfaces keep their proportion to the control radius.
        let k = t.radius / RADIUS;
        let box_rect = Rect::new(r.x, r.y + (r.h - 18.0) / 2.0, 18.0, 18.0);
        let beside = Rect::new(r.x + 28.0, r.y, r.w - 28.0, r.h);
        match &w.kind {
            Kind::Heading => p.bold(r, &w.label, t.text, TITLE, Align::Left),
            Kind::Label => p.text(r, &w.label, t.muted, SMALL, Align::Left),
            Kind::Title => {
                p.icon(Icon::Logo, Rect::new(14.0, 13.0, 14.0, 14.0), t.accent);
                p.bold(
                    Rect::new(36.0, r.y, r.w - 36.0, r.h),
                    &w.label,
                    t.muted,
                    SMALL,
                    Align::Left,
                );
            }
            Kind::Caption(glyph) => {
                if hot {
                    let bg = if w.id == CAPTION_CLOSE {
                        t.danger
                    } else {
                        t.hover
                    };
                    p.fill(r, 0.0, bg);
                }
                let color = if hot && w.id == CAPTION_CLOSE {
                    t.on_danger
                } else {
                    t.muted
                };
                p.plain_icon(*glyph, Rect::new(r.x + 18.0, r.y + 15.0, 10.0, 10.0), color);
            }
            Kind::Button { primary, danger } => {
                if !w.enabled {
                    p.fill(r, t.radius, t.surface);
                    p.bold(r, &w.label, t.muted, BODY, Align::Center);
                } else if *primary {
                    let to = t.accent.mix(t.accent2, if hot { 0.9 } else { 0.6 });
                    p.out.push(Cmd::Gradient {
                        rect: r,
                        radius: t.radius,
                        from: t.accent,
                        to,
                    });
                    p.bold(r, &w.label, t.on_accent, BODY, Align::Center);
                } else if *danger {
                    let bg = if hot {
                        t.danger
                    } else {
                        t.raised.mix(t.danger, 0.14)
                    };
                    p.fill(r, t.radius, bg);
                    let fg = if hot { t.on_danger } else { t.danger };
                    p.bold(r, &w.label, fg, BODY, Align::Center);
                } else {
                    p.fill(r, t.radius, if hot { t.hover } else { t.raised });
                    p.stroke(r, t.radius, t.border, 1.0);
                    p.text(r, &w.label, t.text, BODY, Align::Center);
                }
            }
            Kind::Tool { icon, text } => {
                if hot {
                    p.fill(r, t.radius, t.hover);
                }
                let size = 15.0;
                let x = if *text {
                    r.x + 9.0
                } else {
                    r.x + (r.w - size) / 2.0
                };
                p.icon(
                    *icon,
                    Rect::new(x, r.y + (r.h - size) / 2.0, size, size),
                    ink,
                );
                if *text {
                    p.text(
                        Rect::new(r.x + 31.0, r.y, r.w - 31.0, r.h),
                        &w.label,
                        ink,
                        SMALL,
                        Align::Left,
                    );
                }
            }
            Kind::Key(style) => {
                let (bg, fg) = match style {
                    KeyStyle::Digit => (t.raised, t.text),
                    KeyStyle::Operator => (t.raised.mix(t.accent2, 0.16), t.accent2),
                    KeyStyle::Clear => (t.raised.mix(t.danger, 0.14), t.danger),
                    KeyStyle::Equals => (t.accent, t.on_accent),
                };
                let bg = if hot { bg.mix(t.text, 0.08) } else { bg };
                p.fill(r, 12.0 * k, bg);
                p.bold(r, &w.label, fg, 17.0, Align::Center);
            }
            Kind::Display(previous) => {
                p.fill(r, 14.0 * k, t.surface);
                let top = Rect::new(r.x + 16.0, r.y + 8.0, r.w - 32.0, 22.0);
                p.text(top, previous, t.muted, BODY, Align::Right);
                let big = Rect::new(r.x + 16.0, r.y + 28.0, r.w - 32.0, r.h - 34.0);
                p.bold(big, &w.label, t.text, 30.0, Align::Right);
            }
            Kind::Checkbox(on) => {
                p.fill(box_rect, 5.0, if *on { t.accent } else { t.surface });
                p.stroke(
                    box_rect,
                    5.0,
                    if *on { t.accent } else { t.outline },
                    if hot { 2.0 } else { 1.0 },
                );
                if *on {
                    p.icon(Icon::Check, box_rect.inset(2.0, 2.0), t.on_accent);
                }
                p.text(beside, &w.label, ink, BODY, Align::Left);
            }
            Kind::Radio(on) => {
                p.fill(box_rect, 9.0, t.surface);
                p.stroke(
                    box_rect,
                    9.0,
                    if *on { t.accent } else { t.outline },
                    if hot { 2.0 } else { 1.0 },
                );
                if *on {
                    p.fill(box_rect.inset(4.0, 4.0), 5.0, t.accent);
                }
                p.text(beside, &w.label, ink, BODY, Align::Left);
            }
            Kind::Switch(on) => {
                let track = Rect::new(r.x, r.y + (r.h - 20.0) / 2.0, 38.0, 20.0);
                p.fill(track, 10.0, if *on { t.accent } else { t.raised });
                if !*on {
                    p.stroke(track, 10.0, t.outline, 1.0);
                }
                let x = if *on { track.x + 21.0 } else { track.x + 3.0 };
                let knob = Rect::new(x, track.y + 3.0, 14.0, 14.0);
                p.fill(knob, 7.0, if *on { t.on_accent } else { t.muted });
                p.text(
                    Rect::new(r.x + 48.0, r.y, r.w - 48.0, r.h),
                    &w.label,
                    ink,
                    BODY,
                    Align::Left,
                );
            }
            Kind::Slider(v) | Kind::Progress(v) => {
                let track = r.inset(SPACE, (r.h - 4.0) / 2.0);
                let done = Rect {
                    w: track.w * v.clamp(0.0, 1.0),
                    ..track
                };
                p.fill(track, 2.0, t.raised);
                p.out.push(Cmd::Gradient {
                    rect: done,
                    radius: 2.0,
                    from: t.accent,
                    to: t.accent2,
                });
                if matches!(w.kind, Kind::Slider(_)) {
                    let knob = Rect::new(track.x + done.w - 7.0, r.y + r.h / 2.0 - 7.0, 14.0, 14.0);
                    p.fill(knob, 7.0, t.text);
                    if hot {
                        p.stroke(knob, 7.0, t.accent, 2.0);
                    }
                }
            }
            Kind::Field(b) => {
                p.fill(r, t.radius, t.surface);
                p.stroke(r, t.radius, if focused { t.accent } else { t.border }, 1.0);
                let inner = r.inset(10.0, 0.0);
                if b.text().is_empty() {
                    p.text(inner, &w.label, t.muted, BODY, Align::Left);
                }
                let marked = if focused {
                    (b.caret().min(b.anchor()), b.caret().max(b.anchor()))
                } else {
                    (0, 0)
                };
                p.out.push(Cmd::Field {
                    rect: inner,
                    text: b.text().into(),
                    color: ink,
                    selection: t.accent,
                    on_selection: t.on_accent,
                    caret: focused.then(|| b.caret()),
                    marked,
                    mono: false,
                });
            }
            Kind::Image(path) => p.out.push(Cmd::Image {
                rect: r,
                path: path.clone(),
            }),
            Kind::Graph(samples) => {
                p.fill(r, 14.0 * k, t.surface);
                p.stroke(r, 14.0 * k, t.border, 1.0);
                let (name, value) = w.label.split_once("   ").unwrap_or((w.label.as_str(), ""));
                p.text(
                    Rect::new(r.x + 14.0, r.y + 8.0, r.w - 28.0, 16.0),
                    name,
                    t.muted,
                    SMALL,
                    Align::Left,
                );
                p.bold(
                    Rect::new(r.x + 14.0, r.y + 24.0, r.w - 28.0, 24.0),
                    value,
                    t.text,
                    18.0,
                    Align::Left,
                );
                let plot = Rect::new(r.x + 10.0, r.y + 52.0, r.w - 20.0, (r.h - 60.0).max(0.0));
                let step = plot.w / (samples.len().max(2) - 1) as f32;
                let at = |i: usize, v: f32| {
                    (
                        plot.x + i as f32 * step,
                        plot.y + plot.h * (1.0 - v.clamp(0.0, 1.0)),
                    )
                };
                let shade = t.surface.mix(t.accent, 0.16);
                for (i, v) in samples.iter().enumerate().skip(1) {
                    let (x, y) = at(i, *v);
                    p.fill(
                        Rect::new(x - step, y, step + 0.5, plot.y + plot.h - y),
                        0.0,
                        shade,
                    );
                }
                for (i, pair) in samples.windows(2).enumerate() {
                    p.line(at(i, pair[0]), at(i + 1, pair[1]), t.accent, 1.8);
                }
            }
            Kind::Editor(view) => {
                p.fill(r, 12.0 * k, t.surface);
                p.stroke(r, 12.0 * k, t.border, 1.0);
                for (i, line) in view.lines.iter().enumerate() {
                    let y = r.y + 4.0 + i as f32 * LINE;
                    p.out.push(Cmd::Field {
                        rect: Rect::new(r.x + SPACE, y, r.w - 2.0 * SPACE, LINE),
                        text: line.text.clone(),
                        color: ink,
                        selection: t.accent,
                        on_selection: t.on_accent,
                        caret: line.caret.filter(|_| focused),
                        marked: line.marked,
                        mono: true,
                    });
                }
            }
            Kind::Tab { selected, icon } | Kind::Nav { selected, icon, .. } => {
                let tint = match &w.kind {
                    Kind::Nav { tint, .. } => t.tint(*tint),
                    _ if *selected => t.accent,
                    _ => t.muted,
                };
                if *selected {
                    p.fill(r, t.radius, t.raised);
                    p.fill(Rect::new(r.x, r.y + 9.0, 3.0, r.h - 18.0), 1.5, t.accent);
                } else if hot {
                    p.fill(r, t.radius, t.hover);
                }
                p.icon(
                    *icon,
                    Rect::new(r.x + 12.0, r.y + (r.h - 15.0) / 2.0, 15.0, 15.0),
                    tint,
                );
                let at = Rect::new(r.x + 36.0, r.y, r.w - 38.0, r.h);
                p.text(
                    at,
                    &w.label,
                    if *selected { t.text } else { t.muted },
                    BODY,
                    Align::Left,
                );
            }
            Kind::Item { selected } => {
                if *selected {
                    p.fill(r.inset(0.0, 1.0), t.radius, t.raised.mix(t.accent, 0.14));
                    p.stroke(
                        r.inset(0.0, 1.0),
                        t.radius,
                        t.raised.mix(t.accent, 0.55),
                        1.0,
                    );
                } else if hot {
                    p.fill(r.inset(0.0, 1.0), t.radius, t.hover);
                }
                p.text(r.inset(10.0, 0.0), &w.label, ink, BODY, Align::Left);
            }
            Kind::Header(cells) => {
                let mut right = r.x + r.w - 8.0;
                for cell in cells.iter().rev() {
                    right -= cell.width;
                    p.text(
                        Rect::new(right, r.y, cell.width - 8.0, r.h),
                        &cell.text,
                        t.muted,
                        SMALL,
                        Align::Right,
                    );
                }
                p.text(
                    Rect::new(r.x + 10.0, r.y, right - r.x - 10.0, r.h),
                    &w.label,
                    t.muted,
                    SMALL,
                    Align::Left,
                );
                p.fill(Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0), 0.0, t.border);
            }
            Kind::Row(row) => {
                let inner = r.inset(0.0, 1.0);
                if row.selected {
                    p.fill(inner, 7.0 * k, t.raised.mix(t.accent, 0.14));
                    p.stroke(inner, 7.0 * k, t.raised.mix(t.accent, 0.55), 1.0);
                } else if hot {
                    p.fill(inner, 7.0 * k, t.hover);
                }
                let mut right = r.x + r.w - 8.0;
                for cell in row.cells.iter().rev() {
                    right -= cell.width;
                    let at = Rect::new(right, r.y, cell.width - 8.0, r.h);
                    if let Some(heat) = cell.heat {
                        let bg = t
                            .background
                            .mix(t.accent2, 0.08 + 0.34 * heat.clamp(0.0, 1.0));
                        p.fill(
                            Rect::new(right + 4.0, r.y + 3.0, cell.width - 6.0, r.h - 6.0),
                            5.0,
                            bg,
                        );
                    }
                    let color = if cell.heat.is_some() { t.text } else { t.muted };
                    p.text(at, &cell.text, color, SMALL, Align::Right);
                }
                let mut left = r.x + 10.0;
                if let Some((icon, tint)) = row.icon {
                    p.icon(
                        icon,
                        Rect::new(left, r.y + (r.h - 15.0) / 2.0, 15.0, 15.0),
                        t.tint(tint),
                    );
                    left += 25.0;
                }
                p.text(
                    Rect::new(left, r.y, right - left - 6.0, r.h),
                    &w.label,
                    ink,
                    BODY,
                    Align::Left,
                );
            }
            Kind::Tile { icon, tint } => {
                if hot || (self.keyboard && focused) {
                    p.fill(r, 14.0 * k, t.hover);
                }
                let color = t.tint(*tint);
                let badge = Rect::new(r.x + (r.w - 48.0) / 2.0, r.y + 10.0, 48.0, 48.0);
                p.out.push(Cmd::Gradient {
                    rect: badge,
                    radius: 14.0 * k,
                    from: t.raised.mix(color, 0.34),
                    to: t.raised.mix(color, 0.12),
                });
                p.icon(*icon, badge.inset(13.0, 13.0), color);
                p.text(
                    Rect::new(r.x + 4.0, r.y + 64.0, r.w - 8.0, 20.0),
                    &w.label,
                    t.text,
                    SMALL,
                    Align::Center,
                );
            }
            Kind::MenuItem => {
                if hot || focused {
                    p.fill(r, 7.0 * k, t.hover);
                }
                p.text(r.inset(10.0, 0.0), &w.label, ink, BODY, Align::Left);
            }
            Kind::Card | Kind::Dialog => {
                let dialog = matches!(w.kind, Kind::Dialog);
                p.fill(r, 14.0 * k, if dialog { t.raised } else { t.surface });
                let edge = if dialog {
                    t.raised.mix(t.accent2, 0.6)
                } else {
                    t.border
                };
                p.stroke(r, 14.0 * k, edge, 1.0);
                let title = Rect::new(r.x + 16.0, r.y + 10.0, r.w - 32.0, 22.0);
                p.bold(title, &w.label, t.text, BODY, Align::Left);
            }
            Kind::Toast => {
                p.fill(r, 12.0 * k, t.raised);
                p.stroke(r, 12.0 * k, t.accent, 1.0);
                p.text(r.inset(14.0, 0.0), &w.label, t.text, BODY, Align::Left);
            }
        }
        if self.keyboard && focused && !matches!(w.kind, Kind::Editor(_) | Kind::Field(_)) {
            p.stroke(r.inset(-2.0, -2.0), t.radius + 2.0, t.focus, 2.0);
        }
    }
}

struct Painter<'a> {
    out: &'a mut Vec<Cmd>,
    icons: IconStyle,
    /// The colour that is drawn translucent in glass styles.
    glass: Option<Color>,
    backdrop: Color,
}

impl Painter<'_> {
    fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        self.out.push(if self.glass == Some(color) {
            Cmd::Glass {
                rect,
                radius,
                color,
                alpha: 0.55,
            }
        } else {
            Cmd::Fill {
                rect,
                radius,
                color,
            }
        });
    }

    fn stroke(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        self.out.push(Cmd::Stroke {
            rect,
            radius,
            color,
            width,
        });
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Color, width: f32) {
        self.out.push(Cmd::Line {
            from,
            to,
            color,
            width,
        });
    }

    fn text(&mut self, rect: Rect, text: &str, color: Color, size: f32, align: Align) {
        self.out.push(Cmd::Text {
            rect,
            text: text.into(),
            color,
            size,
            bold: false,
            align,
        });
    }

    fn bold(&mut self, rect: Rect, text: &str, color: Color, size: f32, align: Align) {
        self.out.push(Cmd::Text {
            rect,
            text: text.into(),
            color,
            size,
            bold: true,
            align,
        });
    }

    fn strokes(&mut self, glyph: Icon, r: Rect, color: Color, width: f32, nodes: bool) {
        for path in glyph.strokes() {
            let at = |p: (f32, f32)| (r.x + p.0 * r.w, r.y + p.1 * r.h);
            for pair in path.windows(2) {
                self.line(at(pair[0]), at(pair[1]), color, width);
            }
            if nodes {
                for p in path.first().into_iter() {
                    let (x, y) = at(*p);
                    self.fill(Rect::new(x - 1.4, y - 1.4, 2.8, 2.8), 0.0, color);
                }
            }
        }
    }

    fn plain_icon(&mut self, glyph: Icon, r: Rect, color: Color) {
        self.strokes(glyph, r, color, 1.3, false);
    }

    fn icon(&mut self, glyph: Icon, r: Rect, color: Color) {
        let around = r.inset(-r.w * 0.22, -r.h * 0.22);
        match self.icons {
            IconStyle::Line => self.strokes(glyph, r, color, 1.4, false),
            IconStyle::Duotone => {
                self.out.push(Cmd::Glass {
                    rect: around,
                    radius: around.w / 2.0,
                    color,
                    alpha: 0.22,
                });
                self.strokes(glyph, r, color, 1.5, false);
            }
            IconStyle::Tile => {
                self.out.push(Cmd::Fill {
                    rect: around,
                    radius: 2.0,
                    color,
                });
                self.strokes(
                    glyph,
                    r.inset(r.w * 0.06, r.h * 0.06),
                    self.backdrop,
                    1.5,
                    false,
                );
            }
            IconStyle::Circuit => self.strokes(glyph, r, color, 1.0, true),
            IconStyle::Soft => {
                let soft = self.backdrop.mix(color, 0.22);
                self.out.push(Cmd::Fill {
                    rect: around,
                    radius: around.w / 2.0,
                    color: soft,
                });
                self.strokes(glyph, r.inset(r.w * 0.05, r.h * 0.05), color, 2.1, false);
            }
        }
    }
}
