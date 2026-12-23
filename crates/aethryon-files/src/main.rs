#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod archive;
#[cfg_attr(not(windows), allow(dead_code))]
mod details;
#[cfg_attr(not(windows), allow(dead_code))]
mod jobs;
#[cfg_attr(not(windows), allow(dead_code))]
mod ops;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};
    use app::{Files, Ops};

    struct Window(Files);

    impl App for Window {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.0.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if let Some(path) = self.0.handle(action)
                && let Err(e) = aethryon_platform::open(&path)
            {
                self.0.status = e.to_string();
            }
            Response::Redraw
        }
        fn modifiers(&mut self, control: bool, shift: bool) {
            self.0.modifiers(control, shift);
        }
        fn can_close(&mut self) -> bool {
            // Cancel first, so no half-written file is left behind.
            self.0.stop();
            !self.0.busy()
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
    let ops = Ops {
        copy: |from, to, progress| {
            aethryon_platform::copy_file(from, to, &|delta| {
                progress
                    .done
                    .fetch_add(delta, std::sync::atomic::Ordering::Relaxed);
                !progress.cancelled()
            })
        },
        recycle: |path| aethryon_platform::recycle(path).map_err(std::io::Error::other),
    };
    let options = Options {
        title: "Aethryon Files".into(),
        width: 900,
        height: 560,
        tick_ms: 200,
        ..Options::default()
    };
    run(Box::new(Window(Files::new(start, ops))), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-files runs on Windows only");
}
