#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_tools::photos::Viewer;
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run};

    struct Window {
        viewer: Viewer,
        handle: isize,
    }

    impl App for Window {
        fn attached(&mut self, window: isize) {
            self.handle = window;
        }
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.viewer.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if self.viewer.handle(action)
                && let Some(path) = aethryon_platform::pick_file(self.handle, false)
            {
                self.viewer.open(&path);
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.viewer.step(steps.signum());
        }
    }

    let mut viewer = Viewer::default();
    let start = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|h| std::path::PathBuf::from(h).join("Pictures"))
        });
    if let Some(path) = start {
        viewer.open(&std::path::absolute(path)?);
    }
    let options = Options {
        title: "Aethryon Photos".into(),
        width: 900,
        height: 620,
        ..Options::default()
    };
    run(Box::new(Window { viewer, handle: 0 }), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-photos runs on Windows only");
}
