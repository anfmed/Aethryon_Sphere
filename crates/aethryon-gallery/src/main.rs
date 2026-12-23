//! Design system gallery.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! `--snapshot <dir>` renders PNGs; `--measure` prints startup time and memory, then exits.
#![forbid(unsafe_code)]

#[cfg_attr(not(windows), allow(dead_code))]
mod pages;

#[cfg(windows)]
mod win {
    use std::path::Path;
    use std::time::Instant;

    use aethryon_ui::theme::{self, Color, Theme};
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run, snapshot_png};

    use super::pages::{Gallery, Overlay};

    impl App for Gallery {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            Gallery::build(self, ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if Gallery::handle(self, action) {
                Response::Quit
            } else {
                Response::Redraw
            }
        }
        fn context(&mut self, x: f32, y: f32) {
            self.open_menu(x, y);
        }
        fn theme(&self) -> Option<Theme> {
            self.forced_theme()
        }
    }

    fn snapshots(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(dir)?;
        let hc = Theme::high_contrast(
            Color(0, 0, 0),
            Color(255, 255, 255),
            Color(255, 255, 0),
            Color(0, 0, 0),
        );
        for (name, t) in [
            ("light", theme::LIGHT),
            ("dark", theme::DARK),
            ("contrast", hc),
        ] {
            for (page, overlay) in [
                (0, Overlay::None),
                (1, Overlay::None),
                (2, Overlay::None),
                (1, Overlay::Dialog),
            ] {
                let mut g = Gallery::new();
                (g.page, g.overlay) = (page, overlay);
                let mut ui = Ui::default();
                Gallery::build(&g, &mut ui, 760.0, 480.0);
                ui.keyboard = true;
                ui.settle_focus();
                let suffix = if overlay == Overlay::Dialog {
                    "-dialog"
                } else {
                    ""
                };
                let file = dir.join(format!("{name}-{page}{suffix}.png"));
                let corner = snapshot_png(
                    &ui.paint(&t, 760.0, 480.0),
                    760,
                    480,
                    &std::path::absolute(file)?,
                )?;
                let want = (t.background.0, t.background.1, t.background.2);
                if corner != want {
                    return Err(format!("{name}: background {corner:?}, expected {want:?}").into());
                }
            }
        }
        Ok(())
    }

    pub fn main() -> Result<(), Box<dyn std::error::Error>> {
        let started = Instant::now();
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let [flag, dir] = args.as_slice()
            && flag == "--snapshot"
        {
            return snapshots(Path::new(dir));
        }
        let measure = args.iter().any(|a| a == "--measure");
        let report = args
            .iter()
            .position(|a| a == "--measure")
            .and_then(|i| args.get(i + 1))
            .cloned();
        let first_frame: Option<Box<dyn FnOnce() -> Response>> = measure.then(|| {
            Box::new(move || {
                let ms = started.elapsed().as_millis();
                let bytes = aethryon_platform::working_set_bytes().unwrap_or(0);
                let line = format!("first_frame_ms={ms} working_set_kb={}\n", bytes / 1024);
                print!("{line}");
                if let Some(path) = report {
                    let _ = std::fs::write(path, line);
                }
                Response::Quit
            }) as Box<dyn FnOnce() -> Response>
        });
        let options = Options {
            title: "Aethryon Gallery".into(),
            width: 760,
            height: 480,
            first_frame,
            ..Options::default()
        };
        run(Box::new(Gallery::new()), options)?;
        Ok(())
    }
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    win::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-gallery runs on Windows only");
}
