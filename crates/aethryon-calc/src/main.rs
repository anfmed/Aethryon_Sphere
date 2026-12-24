#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod eval;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};

    struct Window(app::Calculator);

    impl App for Window {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.0.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            self.0.handle(action);
            Response::Redraw
        }
        fn command(&mut self, command: Command) -> Response {
            if command == Command::Escape {
                self.0.clear();
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.0.scroll(steps);
        }
    }

    let options = Options {
        title: "Aethryon Calculator".into(),
        width: 600,
        height: 540,
        ..Options::default()
    };
    run(Box::new(Window(app::Calculator::default())), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-calc runs on Windows only");
}
