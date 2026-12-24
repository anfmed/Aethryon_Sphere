#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::cell::Cell;

    use aethryon_platform::Pty;
    use aethryon_tools::term::Screen;
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};

    struct Window {
        screen: Screen,
        pty: Pty,
        /// Size the window asked for while building.
        wanted: Cell<(usize, usize)>,
    }

    impl Window {
        fn send(&mut self, action: Action) {
            if let Some(bytes) = self.screen.input(action) {
                // A closed shell is noticed by the next tick.
                let _ = self.pty.write(&bytes);
            }
        }
    }

    impl App for Window {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.wanted.set(Screen::fit(width, height));
            self.screen.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            self.send(action);
            Response::Redraw
        }
        fn command(&mut self, command: Command) -> Response {
            match command {
                // Ctrl+A..Z reach the program as control codes.
                Command::Shortcut(c) => {
                    let _ = self.pty.write(&[c - b'A' + 1]);
                }
                Command::Escape => {
                    let _ = self.pty.write(&[0x1b]);
                }
                _ => {}
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.screen.scroll(steps);
        }
        fn tick(&mut self) -> bool {
            let mut changed = false;
            let (columns, rows) = self.wanted.get();
            if (columns, rows) != (self.screen.columns, self.screen.rows) {
                self.screen.resize(columns, rows);
                self.pty
                    .resize(self.screen.columns as i16, self.screen.rows as i16);
                changed = true;
            }
            // Bounded per tick, so a flood of output cannot freeze the window.
            for chunk in self.pty.output.try_iter().take(64) {
                self.screen.feed(&chunk);
                changed = true;
            }
            changed
        }
    }

    let shell = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "powershell.exe -NoLogo".into());
    let window = Window {
        screen: Screen::new(100, 28),
        pty: Pty::spawn(&shell, 100, 28)?,
        wanted: Cell::new((100, 28)),
    };
    let options = Options {
        title: "Aethryon Terminal".into(),
        width: 820,
        height: 620,
        tick_ms: 30,
        ..Options::default()
    };
    run(Box::new(window), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-terminal runs on Windows only");
}
