//! Widget list, focus, input handling and painting.
use crate::theme::{BODY, RADIUS, SPACE, TITLE, Theme};
use crate::{Cmd, Icon, Rect, TextBuffer};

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
}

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
            .filter(|w| w.layer == top && w.enabled && w.kind.focusable())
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
            .find(|w| w.layer == top && w.enabled && w.kind.focusable() && w.rect.contains(x, y))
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

    pub fn paint(&self, t: &Theme, width: f32, height: f32) -> Vec<Cmd> {
        let mut out = vec![Cmd::Fill {
            rect: Rect::new(0.0, 0.0, width, height),
            radius: 0.0,
            color: t.background,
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
        let hot = self.hover == Some(w.id) || self.pressed == Some(w.id);
        let ink = if w.enabled { t.text } else { t.muted };
        let fill = |rect, radius, color| Cmd::Fill {
            rect,
            radius,
            color,
        };
        let stroke = |rect, radius, color, width| Cmd::Stroke {
            rect,
            radius,
            color,
            width,
        };
        let text = |rect, color, centered| Cmd::Text {
            rect,
            text: w.label.clone(),
            color,
            size: BODY,
            bold: false,
            centered,
        };
        // Square indicator on the left, label to the right.
        let box_rect = Rect::new(r.x, r.y + (r.h - 18.0) / 2.0, 18.0, 18.0);
        let beside = Rect::new(r.x + 26.0, r.y, r.w - 26.0, r.h);
        match &w.kind {
            Kind::Heading => out.push(Cmd::Text {
                rect: r,
                text: w.label.clone(),
                color: t.text,
                size: TITLE,
                bold: true,
                centered: false,
            }),
            Kind::Label => out.push(text(r, t.muted, false)),
            Kind::Button { primary, danger } => {
                let (bg, fg) = match (w.enabled, primary, danger) {
                    (false, ..) => (t.surface, t.muted),
                    (_, _, true) => (t.danger, t.on_danger),
                    (_, true, _) => (t.accent, t.on_accent),
                    _ => (t.surface, t.text),
                };
                out.push(fill(r, RADIUS, bg));
                out.push(stroke(r, RADIUS, t.border, if hot { 2.0 } else { 1.0 }));
                out.push(text(r, fg, true));
            }
            Kind::Checkbox(on) => {
                out.push(fill(box_rect, 4.0, if *on { t.accent } else { t.surface }));
                out.push(stroke(box_rect, 4.0, t.border, if hot { 2.0 } else { 1.0 }));
                if *on {
                    icon(out, Icon::Check, box_rect.inset(2.0, 2.0), t.on_accent);
                }
                out.push(text(beside, ink, false));
            }
            Kind::Radio(on) => {
                out.push(fill(box_rect, 9.0, t.surface));
                out.push(stroke(box_rect, 9.0, t.border, if hot { 2.0 } else { 1.0 }));
                if *on {
                    out.push(fill(box_rect.inset(4.0, 4.0), 5.0, t.accent));
                }
                out.push(text(beside, ink, false));
            }
            Kind::Switch(on) => {
                let track = Rect::new(r.x, r.y + (r.h - 20.0) / 2.0, 40.0, 20.0);
                let knob_x = if *on { track.x + 23.0 } else { track.x + 3.0 };
                out.push(fill(track, 10.0, if *on { t.accent } else { t.surface }));
                out.push(stroke(track, 10.0, t.border, if hot { 2.0 } else { 1.0 }));
                let knob = Rect::new(knob_x, track.y + 3.0, 14.0, 14.0);
                out.push(fill(knob, 7.0, if *on { t.on_accent } else { t.text }));
                out.push(text(
                    Rect::new(r.x + 48.0, r.y, r.w - 48.0, r.h),
                    ink,
                    false,
                ));
            }
            Kind::Slider(v) | Kind::Progress(v) => {
                let track = r.inset(SPACE, (r.h - 6.0) / 2.0);
                let done = Rect {
                    w: track.w * v.clamp(0.0, 1.0),
                    ..track
                };
                out.push(fill(track, 3.0, t.border));
                out.push(fill(done, 3.0, t.accent));
                if matches!(w.kind, Kind::Slider(_)) {
                    let knob = Rect::new(track.x + done.w - 8.0, r.y + r.h / 2.0 - 8.0, 16.0, 16.0);
                    out.push(fill(knob, 8.0, t.accent));
                    out.push(stroke(knob, 8.0, t.text, if hot { 2.0 } else { 1.0 }));
                }
            }
            Kind::Field(b) => {
                let focused = self.focus == Some(w.id);
                out.push(fill(r, RADIUS, t.surface));
                out.push(stroke(
                    r,
                    RADIUS,
                    if focused { t.accent } else { t.border },
                    1.0,
                ));
                out.push(Cmd::Field {
                    rect: r.inset(SPACE, 0.0),
                    text: b.text().into(),
                    color: ink,
                    selection: t.accent,
                    on_selection: t.on_accent,
                    caret: focused.then(|| b.caret()),
                    marked: if focused {
                        (b.caret().min(b.anchor()), b.caret().max(b.anchor()))
                    } else {
                        (0, 0)
                    },
                    mono: false,
                });
            }
            Kind::Image(path) => out.push(Cmd::Image {
                rect: r,
                path: path.clone(),
            }),
            Kind::Graph(samples) => {
                out.push(fill(r, RADIUS, t.surface));
                out.push(stroke(r, RADIUS, t.border, 1.0));
                let inner = r.inset(4.0, 4.0);
                let step = inner.w / (samples.len().max(2) - 1) as f32;
                let at = |i: usize, v: f32| {
                    (
                        inner.x + i as f32 * step,
                        inner.y + inner.h * (1.0 - v.clamp(0.0, 1.0)),
                    )
                };
                for (i, pair) in samples.windows(2).enumerate() {
                    let (from, to) = (at(i, pair[0]), at(i + 1, pair[1]));
                    out.push(Cmd::Line {
                        from,
                        to,
                        color: t.accent,
                        width: 2.0,
                    });
                }
                let title = Rect::new(r.x + SPACE, r.y, r.w - SPACE, 24.0);
                out.push(text(title, t.text, false));
            }
            Kind::Editor(view) => {
                let focused = self.focus == Some(w.id);
                out.push(fill(r, RADIUS, t.surface));
                out.push(stroke(
                    r,
                    RADIUS,
                    if focused { t.accent } else { t.border },
                    1.0,
                ));
                for (i, line) in view.lines.iter().enumerate() {
                    let y = r.y + 4.0 + i as f32 * LINE;
                    out.push(Cmd::Field {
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
            Kind::Tab {
                selected,
                icon: glyph,
            } => {
                if *selected || hot {
                    out.push(fill(r, RADIUS, t.surface));
                }
                if *selected {
                    let bar = Rect::new(r.x, r.y + 8.0, 3.0, r.h - 16.0);
                    out.push(fill(bar, 1.5, t.accent));
                }
                let box_ = Rect::new(r.x + 12.0, r.y + (r.h - 16.0) / 2.0, 16.0, 16.0);
                icon(out, *glyph, box_, ink);
                out.push(text(
                    Rect::new(r.x + 40.0, r.y, r.w - 40.0, r.h),
                    ink,
                    false,
                ));
            }
            Kind::Item { selected } => {
                let (bg, fg) = if *selected {
                    (t.accent, t.on_accent)
                } else {
                    (t.surface, ink)
                };
                out.push(fill(r, RADIUS, bg));
                if hot {
                    out.push(stroke(r, RADIUS, t.border, 1.0));
                }
                out.push(text(r.inset(SPACE, 0.0), fg, false));
            }
            Kind::MenuItem => {
                out.push(fill(r, 0.0, t.surface));
                if hot || self.focus == Some(w.id) {
                    out.push(stroke(r, RADIUS, t.accent, 2.0));
                }
                out.push(text(r.inset(SPACE, 0.0), ink, false));
            }
            Kind::Card | Kind::Dialog => {
                out.push(fill(r, RADIUS * 2.0, t.surface));
                out.push(stroke(r, RADIUS * 2.0, t.border, 1.0));
                let title = Rect::new(r.x + 16.0, r.y + 8.0, r.w - 32.0, 24.0);
                out.push(Cmd::Text {
                    rect: title,
                    text: w.label.clone(),
                    color: t.text,
                    size: BODY,
                    bold: true,
                    centered: false,
                });
            }
            Kind::Toast => {
                out.push(fill(r, RADIUS, t.text));
                out.push(text(r.inset(12.0, 0.0), t.background, false));
            }
        }
        if self.keyboard && self.focus == Some(w.id) {
            out.push(stroke(r.inset(-3.0, -3.0), RADIUS + 3.0, t.focus, 2.0));
        }
    }
}

fn icon(out: &mut Vec<Cmd>, glyph: Icon, r: Rect, color: crate::theme::Color) {
    for path in glyph.strokes() {
        for pair in path.windows(2) {
            let at = |p: (f32, f32)| (r.x + p.0 * r.w, r.y + p.1 * r.h);
            out.push(Cmd::Line {
                from: at(pair[0]),
                to: at(pair[1]),
                color,
                width: 1.6,
            });
        }
    }
}
