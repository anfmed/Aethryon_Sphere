//! Maps widgets to an AccessKit tree, which Windows exposes through UI Automation.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Rect, Role, Toggled,
    TreeId, TreeInfo, TreeUpdate,
};
use aethryon_ui::{Kind, Ui};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub(crate) const WM_ACCESS: u32 = WM_APP + 1;
const ROOT: NodeId = NodeId(0);

pub(crate) fn tree(ui: &Ui, title: &str, scale: f32) -> TreeUpdate {
    let top = ui.widgets.iter().map(|w| w.layer).max().unwrap_or(0);
    let mut root = Node::new(Role::Window);
    root.set_label(title);
    let mut nodes = Vec::new();
    for w in ui.widgets.iter().filter(|w| w.layer == top) {
        let role = match w.kind {
            Kind::Heading => Role::Heading,
            Kind::Label => Role::Label,
            Kind::Button { .. } => Role::Button,
            Kind::Checkbox(_) => Role::CheckBox,
            Kind::Switch(_) => Role::Switch,
            Kind::Radio(_) => Role::RadioButton,
            Kind::Slider(_) => Role::Slider,
            Kind::Progress(_) => Role::ProgressIndicator,
            Kind::Field(_) => Role::TextInput,
            Kind::Tab { .. } => Role::Tab,
            Kind::Item { .. } => Role::ListBoxOption,
            Kind::MenuItem => Role::MenuItem,
            Kind::Card => Role::Group,
            Kind::Dialog => Role::Dialog,
            Kind::Toast => Role::Status,
            Kind::Nav { .. } => Role::Tab,
            Kind::Tool { .. } | Kind::Key(_) | Kind::Tile { .. } | Kind::Caption(_) => Role::Button,
            Kind::Display(_) => Role::Status,
            Kind::Header(_) => Role::ColumnHeader,
            Kind::Row(_) => Role::ListBoxOption,
            Kind::Title => Role::TitleBar,
            Kind::Image(_) => Role::Image,
            Kind::Graph(_) => Role::Figure,
            Kind::Editor(_) => Role::MultilineTextInput,
        };
        let mut n = Node::new(role);
        match &w.kind {
            Kind::Label => n.set_value(w.label.as_str()),
            _ => n.set_label(w.label.as_str()),
        }
        match &w.kind {
            Kind::Checkbox(on) | Kind::Switch(on) | Kind::Radio(on) => {
                n.set_toggled(Toggled::from(*on))
            }
            Kind::Slider(v) | Kind::Progress(v) => {
                n.set_numeric_value(f64::from(*v) * 100.0);
                n.set_min_numeric_value(0.0);
                n.set_max_numeric_value(100.0);
            }
            Kind::Field(b) => n.set_value(b.text()),
            Kind::Editor(view) => {
                let lines: Vec<&str> = view.lines.iter().map(|l| l.text.as_str()).collect();
                n.set_value(lines.join("\n"));
            }
            Kind::Tab { selected, .. } | Kind::Item { selected } | Kind::Nav { selected, .. } => {
                n.set_selected(*selected);
            }
            Kind::Row(row) => {
                n.set_selected(row.selected);
                // Columns are read after the name.
                let mut all = vec![w.label.clone()];
                all.extend(row.cells.iter().map(|c| c.text.clone()));
                n.set_description(all.join(", "));
            }
            _ => {}
        }
        if !w.enabled {
            n.set_disabled();
        } else if w.kind.focusable() {
            n.add_action(Action::Focus);
            n.add_action(Action::Click);
            if matches!(w.kind, Kind::Slider(_) | Kind::Field(_)) {
                n.add_action(Action::SetValue);
            }
        }
        let s = f64::from(scale);
        let r = w.rect;
        n.set_bounds(Rect {
            x0: f64::from(r.x) * s,
            y0: f64::from(r.y) * s,
            x1: f64::from(r.x + r.w) * s,
            y1: f64::from(r.y + r.h) * s,
        });
        root.push_child(NodeId(w.id));
        nodes.push((NodeId(w.id), n));
    }
    nodes.push((ROOT, root));
    let focus = ui.focus.filter(|&f| nodes.iter().any(|(id, _)| id.0 == f));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus: focus.map_or(ROOT, NodeId),
    }
}

/// Latest tree, handed out when an assistive client first asks.
pub(crate) struct Activation(pub Rc<RefCell<Option<TreeUpdate>>>);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.borrow().clone()
    }
}

/// Requests may arrive on another thread, so they are queued and posted to the window.
pub(crate) struct Requests {
    pub queue: Arc<Mutex<Vec<ActionRequest>>>,
    pub window: isize,
}

impl ActionHandler for Requests {
    fn do_action(&mut self, request: ActionRequest) {
        if let Ok(mut q) = self.queue.lock() {
            q.push(request);
        }
        let hwnd = HWND(self.window as *mut _);
        // SAFETY: posting to a window handle is thread-safe and fails harmlessly if gone.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_ACCESS, WPARAM(0), LPARAM(0)) };
    }
}
