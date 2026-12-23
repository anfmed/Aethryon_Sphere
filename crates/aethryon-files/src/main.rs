#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod ops;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};
    use app::{Effect, Files};

    struct Window(Files);

    impl App for Window {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.0.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            let result = match self.0.handle(action) {
                Effect::None => Ok(()),
                Effect::Open(path) => aethryon_platform::open(&path),
                Effect::Recycle(path) => {
                    aethryon_platform::recycle(&path).map(|()| self.0.refresh())
                }
            };
            if let Err(e) = result {
                self.0.status = e.to_string();
            }
            Response::Redraw
        }
        fn command(&mut self, command: Command) -> Response {
            match command {
                Command::Delete => self.0.ask_delete(),
                Command::Back => self.0.up(),
                Command::Refresh => self.0.refresh(),
                _ => {}
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.0.scroll(steps);
        }
        fn tick(&mut self) -> bool {
            self.0.poll()
        }
    }

    let start = std::env::args_os()
        .nth(1)
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(std::env::current_dir, std::path::absolute)?;
    let options = Options {
        title: "Aethryon Files".into(),
        tick_ms: 200,
        ..Options::default()
    };
    run(Box::new(Window(Files::new(start))), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-files runs on Windows only");
}
