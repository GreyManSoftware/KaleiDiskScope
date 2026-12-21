#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod companion;
mod files;
mod gpu;
mod icon;
mod platform;
mod scan;
mod scene;
mod ui;
use files::{File, Filter, Type, estimate};
use iced::{
    Size, Subscription, Task,
    keyboard::{self, Key, key::Named},
    window,
};
use platform::{Kind, Volume};
use scan::{CHUNK, Engine, Request, Snapshot, State};
use scene::{Camera, Mode};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

const PAGE: usize = 6;
#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    Explore,
    Drives,
    Review,
    Confirm,
    Filters,
    Details,
    Companion,
}
#[derive(Debug, Clone)]
enum Msg {
    Share(std::net::Ipv4Addr),
    EndShare,
    CopyCode,
    Accept,
    Tick,
    Interrupted,
    View(Mode),
    Camera(f32, f32),
    Reset,
    Pick(usize),
    Page(isize),
    Panel(Panel),
    Drive(Option<usize>),
    Refresh,
    #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
    ChooseFolders,
    #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
    Privacy,
    PollMounts,
    Detected(Vec<Volume>),
    Shift(bool),
    Volumes(Vec<Volume>),
    Scan(usize),
    Pause(usize),
    Stop(usize),
    Hidden,
    Search(String),
    Kind(Type),
    Min(u64),
    Days(u64),
    Folder(Option<PathBuf>),
    ClearFilters,
    Toggle,
    Remove(usize),
    Clear,
    Reveal,
    Copy,
    Identify,
    Note(String),
    Delete,
    Deleted(Vec<(PathBuf, Result<(), String>)>),
    Key(Key),
    List,
    Snapshot,
    Shot(window::Screenshot),
}
struct App {
    sharing: Option<companion::Session>,
    suggested: Vec<File>,
    addresses: Vec<std::net::Ipv4Addr>,
    volumes: Vec<Volume>,
    engine: Option<Engine>,
    data: Snapshot,
    filter: Filter,
    search: String,
    mode: Mode,
    cameras: [Camera; 3],
    panel: Panel,
    selected: Option<File>,
    page: usize,
    queue: Vec<File>,
    failures: HashMap<PathBuf, String>,
    busy: bool,
    shift: bool,
    polling: bool,
    note: String,
    demo: bool,
    custom: bool,
    waiting: bool,
    list: bool,
    capture: Option<String>,
}
use kalei_core::{bytes, short};
fn save(s: window::Screenshot, path: &str) {
    let mut encoder = png::Encoder::new(
        std::fs::File::create(path).unwrap(),
        s.size.width,
        s.size.height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&s.rgba)
        .unwrap()
}
fn preference() -> Option<PathBuf> {
    dirs::config_dir().map(|p| p.join("KaleiDiskScope").join("view"))
}
const STORE: bool = cfg!(all(target_os = "macos", feature = "mac-app-store"));

fn inventory() -> Vec<Volume> {
    let mut vols = platform::mounts();
    vols.sort_by_key(|v| (v.kind as u8, v.root.clone()));
    vols
}
fn demo() -> (Vec<Volume>, Snapshot) {
    let mut vols = vec![];
    for (i, name) in ["Studio SSD", "Atlas", "Vault"].iter().enumerate() {
        let mut v = Volume::folder(PathBuf::from(format!("/Volumes/{name}")));
        v.fs = "Sample".into();
        v.total = 1_000_000_000_000;
        v.free = 156_000_000_000 * (i as u64 + 1);
        vols.push(v)
    }
    let names = [
        "Preview_04.mov",
        "Ubuntu.vdi",
        "Studio_2024.zip",
        "A001_C074.mxf",
        "model_7b.bin",
        "Sessions.tar",
    ];
    let mut rows = vec![];
    for i in 0..CHUNK {
        let drive = [0, 1, 2, 1, 0, 2][i % 6];
        let hidden = i == 0 || i == 4 || i % 7 == 5;
        let name = names.get(i).map(|s| s.to_string()).unwrap_or_else(|| {
            format!(
                "Project_{i:03}.{}",
                ["mov", "img", "zip", "bin", "mp4", "vdi", "tar"][i % 7]
            )
        });
        let size = if i < 6 {
            [486, 324, 271, 189, 147, 112][i] * 100_000_000
        } else {
            (11e9 * (-((i - 6) as f64) / 19.).exp()) as u64
        };
        rows.push(File {
            parent: vols[drive]
                .root
                .join(if hidden {
                    "Users/alex/.cache/Studio/Renders"
                } else {
                    "Projects/Archive"
                })
                .into(),
            kind: Type::classify(Path::new(&name)),
            name: name.into(),
            drive,
            logical: size,
            hidden,
            info: platform::Info {
                device: drive as u64,
                inode: (i + 1) as u64,
                links: 1,
                allocated: size,
            },
            modified: Some(
                std::time::UNIX_EPOCH + Duration::from_secs(1740000000 + i as u64 * 123451),
            ),
        })
    }
    let progress = vols
        .iter()
        .map(|_| scan::Progress {
            state: State::Finished,
            files: 32,
            ..Default::default()
        })
        .collect();
    (
        vols,
        Snapshot {
            count: rows.len(),
            rows,
            progress,
            ..Default::default()
        },
    )
}

fn background<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
    map: impl Fn(T) -> Msg + Send + 'static,
) -> Task<Msg> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    Task::perform(rx, move |r| match r {
        Ok(t) => map(t),
        Err(_) => Msg::Interrupted,
    })
}
impl App {
    fn new() -> Self {
        let mut args = std::env::args_os().skip(1);
        let mut folder = None;
        let mut demo_mode = false;
        let mut capture = None;
        let mut mode = preference()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| Mode::ALL.into_iter().find(|m| m.label() == s))
            .unwrap_or_default();
        while let Some(a) = args.next() {
            match a.to_str() {
                Some("--demo") => demo_mode = true,
                Some("--folder") => {
                    folder = Some(args.next().expect("--folder requires a directory"))
                }
                Some("--view") => {
                    let s = args
                        .next()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase();
                    mode = Mode::ALL
                        .into_iter()
                        .find(|m| m.label().to_lowercase() == s)
                        .expect("Use prism, skyline, or orbit")
                }
                Some("--capture") => {
                    capture = Some(
                        args.next()
                            .expect("Missing image path")
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
                _ => {
                    eprintln!(
                        "Usage: kaleidiskscope [--demo | --folder PATH] [--view prism|skyline|orbit] [--capture FILE]"
                    );
                    std::process::exit(2)
                }
            }
        }
        Self::init(folder, demo_mode, mode, capture)
    }
    #[cfg(test)]
    fn new_demo() -> Self {
        Self::init(None, true, Mode::Prism, None)
    }
    fn init(
        folder: Option<std::ffi::OsString>,
        demo_mode: bool,
        mode: Mode,
        capture: Option<String>,
    ) -> Self {
        let custom = STORE || folder.is_some();
        let (volumes, data) = if demo_mode {
            demo()
        } else {
            let vols = if STORE {
                Vec::new()
            } else if let Some(p) = folder {
                vec![
                    files::custom_volume(Path::new(&p)).expect("Cannot access the selected folder"),
                ]
            } else {
                inventory()
            };
            (vols, Snapshot::default())
        };
        let mut app = Self {
            sharing: None,
            suggested: vec![],
            addresses: vec![],
            volumes,
            engine: None,
            data,
            filter: Filter::default(),
            search: String::new(),
            mode,
            cameras: [Camera::default(); 3],
            panel: Panel::Explore,
            selected: None,
            page: 0,
            queue: vec![],
            failures: HashMap::new(),
            busy: false,
            shift: false,
            polling: false,
            note: String::new(),
            demo: demo_mode,
            custom,
            waiting: false,
            list: false,
            capture,
        };
        if demo_mode {
            app.selected = Some(app.data.rows[0].clone());
            app.queue = app.data.rows[1..3].to_vec()
        } else if STORE {
            app.panel = Panel::Drives;
        } else {
            app.restart()
        }
        app
    }
    // Keep drive slots stable. A detached drive can still have files in the queue.
    fn sync_mounts(&mut self, mut now: Vec<Volume>) {
        if now.is_empty() {
            return;
        }
        let mut changed = false;
        for v in &mut self.volumes {
            if let Some(i) = now.iter().position(|n| n.root == v.root) {
                let new = now.remove(i);
                changed |= new.kind != v.kind || new.fs != v.fs || new.aliases != v.aliases;
                *v = new;
            } else if v.kind != Kind::Offline {
                v.kind = Kind::Offline;
                v.free = 0;
                v.total = 0;
                changed = true;
            }
        }
        changed |= !now.is_empty();
        self.volumes.extend(now);
        if changed {
            self.data
                .progress
                .resize(self.volumes.len(), scan::Progress::default());
            self.send(Request::Mounts(self.volumes.clone()));
            self.note = "Mounted drives changed. Open All drives to check scan status.".into();
        }
    }
    fn restart(&mut self) {
        self.sharing = None;
        self.suggested.clear();
        self.filter.drive = None;
        self.filter.chunk = 0;
        self.filter.folder = None;
        self.page = 0;
        self.selected = None;
        self.data = Snapshot {
            progress: vec![scan::Progress::default(); self.volumes.len()],
            ..Default::default()
        };
        let mut engine = Engine::new(self.volumes.clone(), self.filter.clone());
        for (i, v) in self.volumes.iter().enumerate() {
            if v.kind == Kind::Local {
                engine.send(Request::Start(i));
                self.data.progress[i].state = State::Scanning
            }
        }
        self.engine = Some(engine);
        self.waiting = true;
    }
    fn send(&mut self, r: Request) {
        if let Some(e) = &mut self.engine {
            e.send(r);
            self.waiting = true
        }
    }
    fn query(&mut self) {
        self.filter.chunk = 0;
        self.page = 0;
        if self.demo {
            let (_, mut data) = demo();
            data.rows.retain(|f| self.filter.matches(f));
            data.count = data.rows.len();
            data.filter = self.filter.clone();
            self.apply(data);
        } else {
            self.send(Request::Query(self.filter.clone()))
        }
    }
    fn apply(&mut self, data: Snapshot) {
        if self
            .engine
            .as_ref()
            .is_some_and(|e| e.revision() != data.revision)
        {
            return;
        }
        self.data = data;
        let mut q = self.filter.clone();
        q.chunk = self.data.filter.chunk;
        if q != self.data.filter {
            return;
        }
        self.filter.chunk = q.chunk;
        self.waiting = false;
        self.page = self.page.min(self.data.rows.len().saturating_sub(1) / PAGE);
        if let Some(idx) = self
            .data
            .rows
            .iter()
            .position(|f| self.selected.as_ref().is_some_and(|s| s.same(f)))
        {
            self.selected = Some(self.data.rows[idx].clone());
        } else {
            self.selected = self.data.rows.get(self.page * PAGE).cloned()
        }
    }
    fn page(&mut self, delta: isize) {
        let per = CHUNK / PAGE;
        let p = (self.filter.chunk * per + self.page)
            .saturating_add_signed(delta)
            .min(self.data.count.saturating_sub(1) / PAGE);
        self.page = p % per;
        if self.filter.chunk != p / per {
            self.filter.chunk = p / per;
            self.send(Request::Query(self.filter.clone()))
        } else {
            self.selected = self.data.rows.get(self.page * PAGE).cloned()
        }
    }
    fn locked(&self, f: &File) -> Option<&'static str> {
        if self.volumes[f.drive].kind == Kind::Offline {
            return Some("Drive offline");
        }
        if self.volumes[f.drive].readonly {
            return Some("Read-only volume");
        }
        if self.volumes[f.drive].kind != Kind::Local {
            return Some("View-only mount");
        }
        f.protection()
    }
    fn update(&mut self, m: Msg) -> Task<Msg> {
        if matches!(m, Msg::Interrupted | Msg::Detected(_) | Msg::Volumes(_)) {
            self.polling = false;
        }
        if self.busy && !matches!(m, Msg::Deleted(_) | Msg::Tick | Msg::Interrupted) {
            return Task::none();
        }
        if !matches!(
            m,
            Msg::PollMounts
                | Msg::Detected(_)
                | Msg::Shift(_)
                | Msg::Tick
                | Msg::Camera(..)
                | Msg::Key(_)
                | Msg::Note(_)
                | Msg::Snapshot
                | Msg::Shot(_)
        ) {
            self.note.clear()
        }
        match m {
            Msg::Share(ip)
                if self.panel == Panel::Companion
                    && self.sharing.is_none()
                    && self.suggested.is_empty() =>
            {
                match companion::Session::start(self, ip) {
                    Ok(s) => self.sharing = Some(s),
                    Err(e) => self.note = e.to_string(),
                }
            }
            Msg::Share(_) => {}
            Msg::CopyCode => {
                if let Some(s) = &self.sharing {
                    self.note = "Private code copied. Clear your clipboard after pairing.".into();
                    return iced::clipboard::write(s.code.clone());
                }
            }
            Msg::EndShare => {
                self.sharing = None;
                self.suggested.clear();
            }
            Msg::Accept => {
                let before = self.queue.len();
                for f in std::mem::take(&mut self.suggested) {
                    if self.locked(&f).is_none() && !self.queue.iter().any(|a| a.same(&f)) {
                        self.queue.push(f)
                    }
                }
                self.note = format!(
                    "Added {} suggestions. Check the entire queue before removing files.",
                    self.queue.len() - before
                );
                self.panel = Panel::Review;
            }
            Msg::Tick => {
                if let Some(s) = &self.sharing {
                    if let Ok(ids) = s.incoming.try_recv() {
                        self.suggested = s
                            .rows
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| ids.contains(i))
                            .map(|(_, f)| f.clone())
                            .collect();
                        self.sharing = None;
                        self.note = "Phone suggestions ready. Open Phone to review.".into();
                    } else if std::time::Instant::now() >= s.until {
                        self.sharing = None;
                        self.note = "Sharing expired".into()
                    }
                }
                if let Some(s) = self.engine.as_ref().and_then(Engine::poll) {
                    self.apply(s)
                }
            }
            Msg::View(mode) => {
                self.mode = mode;
                self.list = false;
                self.panel = Panel::Explore;
                if !self.demo
                    && self.capture.is_none()
                    && let Some(p) = preference()
                {
                    let _ = std::fs::create_dir_all(p.parent().unwrap());
                    let _ = std::fs::write(p, mode.label());
                }
            }
            Msg::List => self.list = !self.list,
            Msg::Camera(a, z) => {
                let c = &mut self.cameras[self.mode as usize];
                c.angle += a;
                c.zoom = (c.zoom * z).clamp(0.60, 2.8)
            }
            Msg::Reset => self.cameras[self.mode as usize] = Camera::default(),
            Msg::Shift(active) => self.shift = active,
            Msg::Pick(i) => {
                if self.shift
                    && i < self.data.rows.len()
                    && let Some(anchor) = self
                        .data
                        .rows
                        .iter()
                        .position(|f| self.selected.as_ref().is_some_and(|s| s.same(f)))
                {
                    let before = self.queue.len();
                    for f in &self.data.rows[anchor.min(i)..=anchor.max(i)] {
                        if self.locked(f).is_none() && !self.queue.iter().any(|a| a.same(f)) {
                            self.queue.push(f.clone())
                        }
                    }
                    self.note = format!("Added {} files to the queue", self.queue.len() - before);
                }
                if let Some(f) = self.data.rows.get(i) {
                    self.page = i / PAGE;
                    self.selected = Some(f.clone())
                }
            }
            Msg::Page(d) => self.page(d),
            Msg::Panel(p) => {
                if p == Panel::Companion {
                    self.addresses = companion::addresses();
                }
                self.panel = p
            }
            Msg::Drive(n) => {
                self.filter.drive = n;
                self.filter.folder = None;
                self.panel = Panel::Explore;
                self.query()
            }
            Msg::PollMounts => {
                if !self.polling && !self.demo && !self.custom {
                    self.polling = true;
                    return background(inventory, Msg::Detected);
                }
            }
            Msg::Detected(vols) => self.sync_mounts(vols),
            #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
            Msg::Privacy => {
                use objc2_app_kit::NSWorkspace;
                use objc2_foundation::{NSString, NSURL};
                let url = NSString::from_str(
                    "https://greymansoftware.github.io/KaleiDiskScope/privacy.html",
                );
                if !NSURL::URLWithString(&url)
                    .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
                {
                    self.note = "Could not open the privacy policy in your browser".into();
                }
            }
            #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
            Msg::ChooseFolders => {
                let paths = platform::choose_folders();
                let mut volumes = if self.demo {
                    vec![]
                } else {
                    self.volumes.clone()
                };
                let before = volumes.len();
                for path in paths {
                    let Ok(volume) = files::custom_volume(&path) else {
                        self.note = "Cannot access the selected folder".into();
                        continue;
                    };
                    if volumes.iter().any(|v| {
                        v.root.starts_with(&volume.root) || volume.root.starts_with(&v.root)
                    }) {
                        self.note = "Choose folders that do not overlap".into();
                        continue;
                    }
                    volumes.push(volume);
                }
                if volumes.len() > before {
                    self.panel = Panel::Explore;
                    return self.update(Msg::Volumes(volumes));
                }
            }
            Msg::Refresh => {
                if self.custom {
                    self.restart()
                } else if !self.polling {
                    self.polling = true;
                    return background(inventory, Msg::Volumes);
                }
            }
            Msg::Volumes(vols) => {
                if self.demo {
                    self.demo = false;
                    self.queue.clear();
                    self.search.clear();
                    self.filter = Filter::default();
                    self.panel = Panel::Explore;
                    self.volumes = vols;
                } else {
                    self.sync_mounts(vols);
                }
                self.restart();
            }
            Msg::Scan(i) => self.send(Request::Start(i)),
            Msg::Pause(i) => self.send(Request::Pause(i)),
            Msg::Stop(i) => self.send(Request::Stop(i)),
            Msg::Hidden => {
                self.filter.hidden = !self.filter.hidden;
                self.query()
            }
            Msg::Search(s) => {
                self.filter.query = s.trim().to_lowercase();
                self.search = s;
                self.query()
            }
            Msg::Kind(t) => {
                self.filter.kind = t;
                self.query()
            }
            Msg::Min(n) => {
                self.filter.min = n;
                self.query()
            }
            Msg::Days(n) => {
                self.filter.days = n;
                self.query()
            }
            Msg::Folder(p) => {
                self.filter.folder = p;
                self.panel = Panel::Explore;
                self.query()
            }
            Msg::ClearFilters => {
                self.filter = Filter::default();
                self.search.clear();
                self.query()
            }
            Msg::Toggle => {
                if let Some(f) = &self.selected {
                    if let Some(i) = self.queue.iter().position(|a| a.same(f)) {
                        self.failures.remove(&f.path());
                        self.queue.remove(i);
                    } else if let Some(s) = self.locked(f) {
                        self.note = s.into()
                    } else {
                        self.queue.push(f.clone())
                    }
                }
            }
            Msg::Remove(i) => {
                if i < self.queue.len() {
                    let f = self.queue.remove(i);
                    self.failures.remove(&f.path());
                }
            }
            Msg::Clear => {
                self.queue.clear();
                self.failures.clear()
            }
            Msg::Copy => {
                if let Some(f) = &self.selected {
                    self.note = "Path copied".into();
                    return iced::clipboard::write(f.path().to_string_lossy().into_owned());
                }
            }
            Msg::Reveal | Msg::Identify => {
                if let Some(f) = self.selected.clone() {
                    if self.demo {
                        self.note = "Sample files have no location on this computer".into()
                    } else if matches!(m, Msg::Reveal) {
                        return background(
                            move || platform::reveal(&f.path()),
                            |r| Msg::Note(r.err().unwrap_or_default()),
                        );
                    } else if self.volumes[f.drive].kind == Kind::Remote {
                        self.note = "Header checks are limited to local files".into()
                    } else {
                        return background(
                            move || f.identify(),
                            |r| Msg::Note(r.unwrap_or_else(|e| e)),
                        );
                    }
                }
            }
            Msg::Note(s) => self.note = s,
            Msg::Interrupted => {
                self.busy = false;
                self.panel = Panel::Review;
                self.note = "Operation stopped. Verify the files before retrying.".into()
            }
            Msg::Delete => {
                if self.panel == Panel::Confirm && !self.demo && !self.queue.is_empty() {
                    if self.queue.iter().any(|f| self.locked(f).is_some()) {
                        self.note = "A queued item is now protected. Check its drive.".into();
                        return Task::none();
                    }
                    self.busy = true;
                    let queue = self.queue.clone();
                    return background(
                        move || queue.iter().map(|f| (f.path(), f.trash())).collect(),
                        Msg::Deleted,
                    );
                }
            }
            Msg::Deleted(done) => {
                self.busy = false;
                self.panel = Panel::Review;
                let mut removed = vec![];
                for (p, r) in done {
                    match r {
                        Ok(()) => {
                            self.queue.retain(|f| f.path() != p);
                            self.failures.remove(&p);
                            removed.push(p)
                        }
                        Err(e) => {
                            self.failures.insert(p, e);
                        }
                    }
                }
                self.note = format!(
                    "Moved {} to Trash · {} still queued",
                    removed.len(),
                    self.queue.len()
                );
                if !removed.is_empty() {
                    self.send(Request::Remove(removed))
                }
            }
            Msg::Key(k) => {
                let action = match k {
                    Key::Named(Named::Escape) => {
                        Some(Msg::Panel(if self.panel == Panel::Confirm {
                            Panel::Review
                        } else {
                            Panel::Explore
                        }))
                    }
                    _ if self.panel != Panel::Explore => None,
                    Key::Character(c) => match c.as_str() {
                        "1" => Some(Msg::View(Mode::Prism)),
                        "2" => Some(Msg::View(Mode::Skyline)),
                        "3" => Some(Msg::View(Mode::Orbit)),
                        _ => None,
                    },
                    Key::Named(Named::Space) => Some(Msg::Toggle),
                    Key::Named(Named::Enter) => Some(Msg::Panel(Panel::Details)),
                    Key::Named(Named::ArrowUp | Named::ArrowDown) => {
                        let step = if k == Key::Named(Named::ArrowUp) {
                            -1
                        } else {
                            1
                        };
                        let idx = self
                            .data
                            .rows
                            .iter()
                            .position(|f| self.selected.as_ref().is_some_and(|s| s.same(f)))
                            .unwrap_or(0);
                        if let Some(i) = idx.checked_add_signed(step)
                            && i < self.data.rows.len()
                        {
                            Some(Msg::Pick(i))
                        } else {
                            Some(Msg::Page(step))
                        }
                    }
                    _ => None,
                };
                if let Some(a) = action {
                    return self.update(a);
                }
            }
            Msg::Snapshot => {
                if !self.scanning() && !self.waiting {
                    return window::latest().and_then(window::screenshot).map(Msg::Shot);
                }
            }
            Msg::Shot(s) => {
                save(s, self.capture.as_ref().unwrap());
                return iced::exit();
            }
        }
        Task::none()
    }
    fn scanning(&self) -> bool {
        self.data
            .progress
            .iter()
            .any(|p| p.state == State::Scanning)
    }
    fn sub(&self) -> Subscription<Msg> {
        let mut subs = vec![iced::event::listen_with(|ev, status, _| match ev {
            iced::Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
                Some(Msg::Shift(mods.shift()))
            }
            iced::Event::Window(window::Event::Unfocused) => Some(Msg::Shift(false)),
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if status == iced::event::Status::Ignored
                    && !modifiers.command()
                    && !modifiers.alt() =>
            {
                Some(Msg::Key(key))
            }
            _ => None,
        })];
        if self.sharing.is_some() || self.waiting || self.scanning() {
            subs.push(iced::time::every(Duration::from_millis(130)).map(|_| Msg::Tick))
        }
        if !self.demo && !self.custom {
            subs.push(iced::time::every(Duration::from_secs(15)).map(|_| Msg::PollMounts))
        }
        if self.capture.is_some() {
            subs.push(iced::time::every(Duration::from_millis(1200)).map(|_| Msg::Snapshot))
        }
        Subscription::batch(subs)
    }
}
fn main() -> iced::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--icon")) {
        icon::write(std::env::args_os().nth(2).expect("Output path").into());
        return Ok(());
    }
    iced::application(App::new, App::update, App::view)
        .title("KaleiDiskScope")
        .theme(|_: &App| iced::Theme::Dark)
        .subscription(App::sub)
        .window(window::Settings {
            icon: icon::window_icon(),
            size: Size::new(1220., 800.),
            min_size: Some(Size::new(990., 700.)),
            ..Default::default()
        })
        .run()
}
#[cfg(test)]
mod tests;
