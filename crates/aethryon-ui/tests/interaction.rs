use aethryon_ui::theme::LIGHT;
use aethryon_ui::{Action, Key, Kind, Rect, TextBuffer, Ui};

fn button() -> Kind {
    Kind::Button {
        primary: false,
        danger: false,
    }
}

fn sample() -> Ui {
    let mut ui = Ui::default();
    ui.add(1, button(), "One", Rect::new(0.0, 0.0, 100.0, 32.0));
    ui.add(2, Kind::Label, "text", Rect::new(0.0, 40.0, 100.0, 32.0));
    ui.add(
        3,
        Kind::Slider(0.5),
        "Volume",
        Rect::new(0.0, 80.0, 116.0, 32.0),
    );
    ui.add(4, button(), "Off", Rect::new(0.0, 120.0, 100.0, 32.0))
        .enabled = false;
    ui.settle_focus();
    ui
}

#[test]
fn tab_skips_labels_and_disabled_and_wraps() {
    let mut ui = sample();
    assert_eq!(ui.focus, Some(1));
    ui.key(Key::Tab, false);
    assert_eq!(ui.focus, Some(3));
    ui.key(Key::Tab, false);
    assert_eq!(ui.focus, Some(1));
    ui.key(Key::Tab, true);
    assert_eq!(ui.focus, Some(3));
}

#[test]
fn keyboard_and_pointer_activate() {
    let mut ui = sample();
    assert_eq!(ui.key(Key::Enter, false), Some(Action::Activated(1)));
    ui.pointer_down(5.0, 5.0);
    assert_eq!(ui.pointer_up(5.0, 5.0), Some(Action::Activated(1)));
    ui.pointer_down(5.0, 5.0);
    assert_eq!(ui.pointer_up(500.0, 5.0), None);
    assert_eq!(ui.pointer_down(58.0, 90.0), Some(Action::Slid(3, 0.5)));
}

#[test]
fn modal_layer_traps_input() {
    let mut ui = sample();
    ui.add(9, button(), "Close", Rect::new(200.0, 0.0, 50.0, 32.0))
        .layer = 1;
    ui.settle_focus();
    ui.key(Key::Tab, false);
    assert_eq!(ui.focus, Some(9));
    assert_eq!(ui.at(5.0, 5.0), None);
    assert_eq!(ui.key(Key::Escape, false), Some(Action::Dismiss));
    assert_eq!(ui.pointer_down(5.0, 5.0), Some(Action::Dismiss));
}

#[test]
fn typing_edits_the_focused_field() {
    let mut ui = Ui::default();
    ui.add(
        1,
        Kind::Field(TextBuffer::new("a")),
        "Name",
        Rect::new(0.0, 0.0, 100.0, 32.0),
    );
    ui.settle_focus();
    assert_eq!(
        ui.insert("ব"),
        Some(Action::Edited(1, TextBuffer::new("aব")))
    );
}

/// Draw-list snapshot. Regenerate with `UPDATE_SNAPSHOT=1 cargo test -p aethryon-ui`.
#[test]
fn draw_list_matches_snapshot() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.snap");
    let now = format!("{:#?}\n", sample().paint(&LIGHT, 300.0, 200.0));
    if std::env::var_os("UPDATE_SNAPSHOT").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let want = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert_eq!(now, want);
}
