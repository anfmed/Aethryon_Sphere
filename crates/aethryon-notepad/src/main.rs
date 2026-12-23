#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod document;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};
    use app::{Effect, Notepad};

    struct Window {
        notepad: Notepad,
        handle: isize,
    }

    impl Window {
        fn perform(&mut self, mut effect: Effect) -> Response {
            loop {
                effect = match effect {
                    Effect::None => return Response::Redraw,
                    Effect::Quit => return Response::Quit,
                    Effect::PickOpen => {
                        if let Some(path) = aethryon_platform::pick_file(self.handle, false) {
                            self.notepad.open(path);
                        }
                        Effect::None
                    }
                    Effect::PickSave => match aethryon_platform::pick_file(self.handle, true) {
                        Some(path) => self.notepad.save_to(path),
                        None => {
                            self.notepad.save_cancelled();
                            Effect::None
                        }
                    },
                };
            }
        }
    }

    impl App for Window {
        fn attached(&mut self, window: isize) {
            self.handle = window;
        }
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.notepad.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            let effect = self.notepad.handle(action);
            self.perform(effect)
        }
        fn command(&mut self, command: Command) -> Response {
            match command {
                Command::Shortcut(letter) => {
                    let effect = self.notepad.shortcut(letter);
                    self.perform(effect)
                }
                _ => Response::Redraw,
            }
        }
        fn scroll(&mut self, steps: i32) {
            self.notepad.scroll(steps);
        }
        fn can_close(&mut self) -> bool {
            self.notepad.can_close()
        }
    }

    let mut notepad = Notepad::new(aethryon_platform::replace_file);
    if let Some(path) = std::env::args_os().nth(1) {
        notepad.open(std::path::absolute(path)?);
    }
    let options = Options {
        title: "Aethryon Notepad".into(),
        width: 760,
        height: 520,
        ..Options::default()
    };
    run(Box::new(Window { notepad, handle: 0 }), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-notepad runs on Windows only");
}
