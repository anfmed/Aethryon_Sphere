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
#[cfg_attr(not(windows), allow(dead_code))]
mod places;
#[cfg_attr(not(windows), allow(dead_code))]
mod treemap;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::Icon;
    use aethryon_ui::theme::Tint;
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Command, Options, Response, run};
    use app::{Files, Ops, Place};

    /// Home folders that exist, then the drives.
    fn places() -> Vec<Place> {
        let mut out = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from) {
            let folders = [
                ("Home", "", Icon::Home, Tint::Mint),
                ("Desktop", "Desktop", Icon::Desktop, Tint::Sky),
                ("Downloads", "Downloads", Icon::Download, Tint::Violet),
                ("Documents", "Documents", Icon::Note, Tint::Amber),
                ("Pictures", "Pictures", Icon::Image, Tint::Rose),
                ("Music", "Music", Icon::Music, Tint::Mint),
                ("Videos", "Videos", Icon::Video, Tint::Sky),
            ];
            for (name, sub, icon, tint) in folders {
                let path = if sub.is_empty() {
                    home.clone()
                } else {
                    home.join(sub)
                };
                if path.is_dir() {
                    out.push(Place {
                        name: name.into(),
                        path,
                        icon,
                        tint,
                    });
                }
            }
        }
        for letter in 'C'..='Z' {
            let path = std::path::PathBuf::from(format!("{letter}:\\"));
            if path.is_dir() {
                let name = format!("Drive {letter}:");
                out.push(Place {
                    name,
                    path,
                    icon: Icon::Drive,
                    tint: Tint::Muted,
                });
            }
        }
        out
    }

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
    let mut files = Files::new(start, ops);
    files.set_places(places());
    if let Ok(data) = aethryon_platform::data_dir() {
        files.saved = places::Saved::load(data.join("places.txt"));
    }
    let options = Options {
        title: "Aethryon Files".into(),
        width: 1040,
        height: 660,
        tick_ms: 200,
        ..Options::default()
    };
    run(Box::new(Window(files)), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-files runs on Windows only");
}
