#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_platform as os;
    use aethryon_tools::clips::History;
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run};

    struct Window {
        history: History,
        handle: isize,
        seen: u32,
    }

    impl App for Window {
        fn attached(&mut self, window: isize) {
            self.handle = window;
        }
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.history.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if let Some(text) = self.history.handle(action) {
                aethryon_window::set_clipboard_text(self.handle, &text);
                self.seen = os::clipboard_sequence();
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.history.scroll(steps);
        }
        fn tick(&mut self) -> bool {
            let now = os::clipboard_sequence();
            if now == self.seen {
                return false;
            }
            self.seen = now;
            if !os::clipboard_is_private()
                && let Some(text) = aethryon_window::clipboard_text(self.handle)
            {
                self.history.add(text);
            }
            true
        }
    }

    let _lock = os::InstanceLock::acquire("Aethryon.Clipboard")?;
    let window = Window {
        history: History::default(),
        handle: 0,
        seen: 0,
    };
    let options = Options {
        title: "Aethryon Clipboard".into(),
        width: 460,
        height: 540,
        tick_ms: 400,
        ..Options::default()
    };
    run(Box::new(window), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-clipboard runs on Windows only");
}
