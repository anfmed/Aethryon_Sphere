//! Photo viewer: the images of one folder.
use std::path::{Path, PathBuf};

use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Icon, Kind, Rect, Ui};

const PREVIOUS: u64 = 1;
const NEXT: u64 = 2;
const OPEN: u64 = 3;

pub fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "ico"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    })
}

#[derive(Default)]
pub struct Viewer {
    images: Vec<PathBuf>,
    current: usize,
}

impl Viewer {
    /// Shows `path`, or the first image if it is a folder.
    pub fn open(&mut self, path: &Path) {
        let folder = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        self.images = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| is_image(p))
            .collect();
        self.images
            .sort_by_key(|p| p.to_string_lossy().to_lowercase());
        self.current = self.images.iter().position(|p| p == path).unwrap_or(0);
    }

    pub fn step(&mut self, by: i32) {
        let n = self.images.len() as i32;
        if n > 0 {
            self.current = (self.current as i32 + by).rem_euclid(n) as usize;
        }
    }

    pub fn current(&self) -> Option<&Path> {
        self.images.get(self.current).map(PathBuf::as_path)
    }

    /// Returns true when the user asked to choose a file.
    pub fn handle(&mut self, action: Action) -> bool {
        match action {
            Action::Activated(PREVIOUS) => self.step(-1),
            Action::Activated(NEXT) => self.step(1),
            Action::Activated(OPEN) => return true,
            _ => {}
        }
        false
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let area = Rect::new(SPACE, SPACE, width - 2.0 * SPACE, height - 56.0);
        match self.current() {
            Some(path) => {
                ui.add(10, Kind::Image(path.into()), "Photo", area);
            }
            None => {
                ui.add(11, Kind::Label, "No images here. Choose Open.", area);
            }
        }
        let y = height - 40.0;
        let tool = |icon| Kind::Tool { icon, text: true };
        ui.add(
            OPEN,
            tool(Icon::Open),
            "Open",
            Rect::new(SPACE, y, 84.0, CONTROL),
        );
        ui.add(
            PREVIOUS,
            tool(Icon::Back),
            "Previous",
            Rect::new(width / 2.0 - 104.0, y, 100.0, CONTROL),
        );
        ui.add(
            NEXT,
            tool(Icon::Video),
            "Next",
            Rect::new(width / 2.0 + 4.0, y, 84.0, CONTROL),
        );
        if let Some(name) = self.current().and_then(Path::file_name) {
            let label = format!(
                "{}   {}/{}",
                name.to_string_lossy(),
                self.current + 1,
                self.images.len()
            );
            ui.add(
                12,
                Kind::Label,
                &label,
                Rect::new(width - 260.0, y, 252.0, CONTROL),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_images_only_and_wraps() {
        let d = std::env::temp_dir().join(format!("aethryon-photos-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["b.PNG", "a.jpg", "notes.txt"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let mut v = Viewer::default();
        v.open(&d.join("b.PNG"));
        assert_eq!(v.current, 1);
        v.step(1);
        assert_eq!(v.current(), Some(d.join("a.jpg").as_path()));
    }
}
