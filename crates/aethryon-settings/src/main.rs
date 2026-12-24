#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run};

    struct Window(app::Settings);

    impl App for Window {
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.0.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if let Some(address) = self.0.handle(action) {
                let _ = aethryon_platform::open(std::path::Path::new(address));
            }
            Response::Redraw
        }
    }

    let file = aethryon_platform::data_dir()?.join("aethryon.conf");
    let options = Options {
        title: "Aethryon Settings".into(),
        width: 760,
        height: 520,
        ..Options::default()
    };
    run(Box::new(Window(app::Settings::new(file))), options)?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-settings runs on Windows only");
}
