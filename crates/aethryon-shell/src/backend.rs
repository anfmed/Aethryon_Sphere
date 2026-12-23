use std::path::PathBuf;
use std::process::Command as Process;
use std::time::{Duration, Instant};

use aethryon_core::log::{Level, Logger};
use aethryon_platform as os;
use aethryon_ui::{Action, Ui};
use aethryon_window::{App, Command, Options, Response};

use crate::model::{RestartPolicy, Shortcut, index};
use crate::views::{self, Launcher};

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// Restarts a crashed bar, and stops after repeated crashes. Explorer keeps running.
pub fn supervise() -> Outcome {
    let _lock = os::InstanceLock::acquire("Aethryon.Shell")?;
    let logger = Logger::new(os::data_dir()?.join("shell.log"), 256 * 1024);
    let exe = std::env::current_exe()?;
    let mut policy = RestartPolicy::new(3, Duration::from_secs(60));
    loop {
        let status = Process::new(&exe).arg("--bar").status()?;
        if status.success() {
            return Ok(());
        }
        logger.log(Level::Error, &format!("bar ended: {status}"))?;
        if !policy.allow(Instant::now()) {
            logger.log(Level::Error, "giving up after repeated crashes")?;
            return Err("the bar keeps crashing; see shell.log".into());
        }
    }
}

fn start(program: &str, argument: Option<&str>) {
    let Ok(mut path) = std::env::current_exe() else {
        return;
    };
    if !program.is_empty() {
        path.set_file_name(program);
    }
    let _ = Process::new(path).args(argument).spawn();
}

#[derive(Default)]
struct Bar {
    window: isize,
    windows: Vec<os::TopWindow>,
    active: isize,
    clock: String,
}

impl Bar {
    fn refresh(&mut self) -> bool {
        let windows: Vec<_> = os::top_windows()
            .into_iter()
            .filter(|w| w.handle != self.window)
            .collect();
        let foreground = os::foreground_window();
        let active = if foreground == self.window {
            self.active
        } else {
            foreground
        };
        let (_, month, day, hour, minute) = os::local_time();
        let clock = format!("{day:02}/{month:02}  {hour:02}:{minute:02}");
        let changed = windows != self.windows || active != self.active || clock != self.clock;
        (self.windows, self.active, self.clock) = (windows, active, clock);
        changed
    }
}

impl App for Bar {
    fn attached(&mut self, window: isize) {
        self.window = window;
        self.refresh();
    }
    fn build(&self, ui: &mut Ui, width: f32, _height: f32) {
        let titles: Vec<String> = self.windows.iter().map(|w| w.title.clone()).collect();
        let active = self.windows.iter().position(|w| w.handle == self.active);
        views::bar(ui, &titles, active, &self.clock, width);
    }
    fn handle(&mut self, action: Action) -> Response {
        let Action::Activated(id) = action else {
            return Response::Redraw;
        };
        match id {
            views::START => start("", Some("--launcher")),
            views::FILES => start("aethryon-files.exe", None),
            views::SYSTEM => start("aethryon-system.exe", None),
            views::EXIT => return Response::Quit,
            _ => {
                let index = id
                    .checked_sub(views::WINDOW)
                    .and_then(|i| usize::try_from(i).ok());
                if let Some(w) = index.and_then(|i| self.windows.get(i)) {
                    let action = if w.handle == self.active {
                        os::WindowAction::Minimize
                    } else {
                        os::WindowAction::Activate
                    };
                    os::act_on_window(w.handle, action);
                    self.active = if w.handle == self.active { 0 } else { w.handle };
                }
            }
        }
        Response::Redraw
    }
    /// Right click on a window button: arrange or close it.
    fn context(&mut self, x: f32, _y: f32) {
        let mut ui = Ui::default();
        let titles: Vec<String> = self.windows.iter().map(|w| w.title.clone()).collect();
        // Lay out at the real width to find the button under the pointer.
        let width = os::screen_width_dips(self.window);
        views::bar(&mut ui, &titles, None, "", width);
        let hit = ui.at(x, 20.0).and_then(|id| id.checked_sub(views::WINDOW));
        let Some(w) = hit.and_then(|i| self.windows.get(i as usize)).cloned() else {
            return;
        };
        use os::WindowAction::*;
        let items = [
            ("Snap left", SnapLeft),
            ("Snap right", SnapRight),
            ("Maximize", Maximize),
            ("Minimize", Minimize),
            ("Close", Close),
        ];
        let names: Vec<&str> = items.iter().map(|i| i.0).collect();
        if let Some(i) = os::popup_menu(self.window, &names) {
            os::act_on_window(w.handle, items[i].1);
        }
    }
    fn command(&mut self, command: Command) -> Response {
        if let Command::Hotkey(id) = command {
            use os::WindowAction::*;
            let action = match id {
                1 => SnapLeft,
                2 => SnapRight,
                3 => Maximize,
                _ => Minimize,
            };
            os::act_on_window(os::foreground_window(), action);
        }
        Response::Redraw
    }
    fn tick(&mut self) -> bool {
        self.refresh()
    }
}

pub fn bar() -> Outcome {
    let options = Options {
        title: "Aethryon Bar".into(),
        height: 44,
        bar: true,
        tick_ms: 500,
        // Win+Alt+Left, Right, Up, Down
        hotkeys: &[(1, 0x25), (2, 0x27), (3, 0x26), (4, 0x28)],
        ..Options::default()
    };
    aethryon_window::run(Box::<Bar>::default(), options)?;
    Ok(())
}

struct Search(Launcher);

impl App for Search {
    fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        self.0.build(ui, width, height);
    }
    fn handle(&mut self, action: Action) -> Response {
        match self.0.handle(action) {
            Some(app) if os::open(&app.path).is_ok() => Response::Quit,
            _ => Response::Redraw,
        }
    }
    fn command(&mut self, command: Command) -> Response {
        if command == Command::Escape {
            Response::Quit
        } else {
            Response::Redraw
        }
    }
    fn scroll(&mut self, steps: i32) {
        self.0.scroll(steps);
    }
}

pub fn launcher() -> Outcome {
    let roots: Vec<PathBuf> = ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|base| PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect();
    let mut launcher = Launcher::default();
    launcher.apps = index(&roots);
    // Aethryon's own programs sit beside this one and have no Start Menu entry yet.
    let exe = std::env::current_exe()?;
    for (name, file) in [
        ("Aethryon Files", "aethryon-files.exe"),
        ("Aethryon System", "aethryon-system.exe"),
        ("Aethryon Calculator", "aethryon-calc.exe"),
        ("Aethryon Notepad", "aethryon-notepad.exe"),
    ] {
        let path = exe.with_file_name(file);
        if path.exists() {
            launcher.apps.push(Shortcut {
                name: name.into(),
                path,
            });
        }
    }
    let options = Options {
        title: "Aethryon Start".into(),
        width: 420,
        height: 520,
        ..Options::default()
    };
    aethryon_window::run(Box::new(Search(launcher)), options)?;
    Ok(())
}
