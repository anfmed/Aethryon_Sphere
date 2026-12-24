#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run};
    use std::path::PathBuf;

    use aethryon_platform as os;
    use aethryon_tools::png;
    use aethryon_ui::{Kind, Rect};

    struct Window {
        handle: isize,
        /// Ticks left before the capture.
        wait: u32,
        last: Option<PathBuf>,
        status: String,
    }

    fn save() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let screen = os::capture_screen()?;
        let home = std::env::var_os("USERPROFILE").ok_or("no user folder")?;
        let folder = PathBuf::from(home).join("Pictures").join("Screenshots");
        std::fs::create_dir_all(&folder)?;
        let (y, mo, d, h, mi) = os::local_time();
        let data = png::encode(screen.width, screen.height, &screen.rgba)?;
        for n in 1..1000 {
            let path = folder.join(format!("Aethryon-{y}{mo:02}{d:02}-{h:02}{mi:02}-{n}.png"));
            match std::fs::File::create_new(&path) {
                Ok(mut file) => {
                    std::io::Write::write_all(&mut file, &data)?;
                    return Ok(path);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("too many screenshots this minute".into())
    }

    impl App for Window {
        fn attached(&mut self, window: isize) {
            self.handle = window;
        }
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            let now = Kind::Button {
                primary: true,
                danger: false,
            };
            ui.add(1, now, "Capture screen", Rect::new(8.0, 8.0, 140.0, 32.0));
            let later = Kind::Button {
                primary: false,
                danger: false,
            };
            ui.add(2, later, "In 5 seconds", Rect::new(156.0, 8.0, 120.0, 32.0));
            if let Some(path) = &self.last {
                let area = Rect::new(8.0, 48.0, width - 16.0, height - 84.0);
                ui.add(3, Kind::Image(path.clone()), "Last screenshot", area);
            }
            ui.add(
                4,
                Kind::Label,
                &self.status,
                Rect::new(8.0, height - 28.0, width - 16.0, 22.0),
            );
        }
        fn handle(&mut self, action: Action) -> Response {
            if let Action::Activated(id @ (1 | 2)) = action {
                // Step aside first so this window is not in the picture.
                os::act_on_window(self.handle, os::WindowAction::Minimize);
                self.wait = if id == 1 { 3 } else { 25 };
            }
            Response::Redraw
        }
        fn tick(&mut self) -> bool {
            if self.wait == 0 {
                return false;
            }
            self.wait -= 1;
            if self.wait > 0 {
                return false;
            }
            match save() {
                Ok(path) => {
                    self.status = format!("Saved {}", path.display());
                    self.last = Some(path);
                }
                Err(e) => self.status = format!("Failed: {e}"),
            }
            os::act_on_window(self.handle, os::WindowAction::Activate);
            true
        }
    }

    let window = Window {
        handle: 0,
        wait: 0,
        last: None,
        status: String::new(),
    };
    let options = Options {
        title: "Aethryon Screenshot".into(),
        width: 640,
        height: 460,
        tick_ms: 200,
        ..Options::default()
    };
    run(Box::new(window), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-screenshot runs on Windows only");
}
