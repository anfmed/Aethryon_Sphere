#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aethryon_tools::emoji::Picker;
    use aethryon_ui::{Action, Ui};
    use aethryon_window::{App, Options, Response, run};

    struct Window {
        picker: Picker,
        handle: isize,
    }

    impl App for Window {
        fn attached(&mut self, window: isize) {
            self.handle = window;
        }
        fn build(&self, ui: &mut Ui, width: f32, height: f32) {
            self.picker.build(ui, width, height);
        }
        fn handle(&mut self, action: Action) -> Response {
            if let Some(symbol) = self.picker.handle(action) {
                aethryon_window::set_clipboard_text(self.handle, symbol);
            }
            Response::Redraw
        }
        fn scroll(&mut self, steps: i32) {
            self.picker.scroll(steps);
        }
    }

    let options = Options {
        title: "Aethryon Emoji".into(),
        width: 440,
        height: 500,
        ..Options::default()
    };
    run(
        Box::new(Window {
            picker: Picker::default(),
            handle: 0,
        }),
        options,
    )?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-emoji runs on Windows only");
}
