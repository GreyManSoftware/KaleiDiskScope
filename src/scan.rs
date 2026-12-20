//! Scanners never call the UI. A single index worker owns the file records and
//! publishes bounded snapshots, so sorting and path filtering stay off the UI thread.
use crate::{
    files::{File, Filter},
    platform::{self, Kind, Volume},
};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering::Relaxed},
        mpsc::{self, Sender, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

pub const CHUNK: usize = 96;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Scanning,
    Paused,
    Cancelled,
    Finished,
}
#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub state: State,
    pub files: usize,
    pub skipped: usize,
    pub last_error: String,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub revision: u64,
    pub rows: Vec<File>,
    pub count: usize,
    pub progress: Vec<Progress>,
    pub filter: Filter,
}
#[derive(Debug)]
pub enum Request {
    Start(usize),
    Pause(usize),
    Stop(usize),
    Query(Filter),
    Mounts(Vec<Volume>),
    Remove(Vec<PathBuf>),
    Quit,
}
pub struct Engine {
    revision: u64,
    tx: Sender<(u64, Request)>,
    latest: Arc<Mutex<Option<Snapshot>>>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.send(Request::Quit)
    }
}
impl Engine {
    pub fn send(&mut self, q: Request) {
        self.revision += 1;
        let _ = self.tx.send((self.revision, q));
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn poll(&self) -> Option<Snapshot> {
        self.latest.lock().ok()?.take()
    }
    pub fn new(vols: Vec<Volume>, initial: Filter) -> Self {
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let out = latest.clone();
        thread::spawn(move || {
            let mut index = Index::new(vols, initial);
            let (sender, batches) = mpsc::sync_channel(12);
            let mut dirty = true;
            let mut revision = 0;
            let mut last = Instant::now() - Duration::from_secs(1);
            loop {
                let mut query = None;
                for (n, cmd) in rx.try_iter() {
                    revision = n;
                    match cmd {
                        Request::Quit => {
                            for d in &index.drives {
                                d.control.store(2, Relaxed)
                            }
                            return;
                        }
                        Request::Mounts(vols) => index.sync_mounts(vols, &sender),
                        Request::Start(i) => index.start(i, sender.clone()),
                        Request::Stop(i) => {
                            let d = &mut index.drives[i];
                            d.control.store(2, Relaxed);
                            d.status.state = State::Cancelled;
                        }
                        Request::Pause(i) => {
                            let d = &mut index.drives[i];
                            if !matches!(d.status.state, State::Scanning | State::Paused) {
                                dirty = true;
                                continue;
                            }
                            let pause = d.status.state == State::Scanning;
                            d.control.store(u8::from(pause), Relaxed);
                            d.status.state = if pause {
                                State::Paused
                            } else {
                                State::Scanning
                            };
                        }
                        Request::Query(q) => query = Some(q),
                        Request::Remove(paths) => {
                            let keys: HashSet<_> =
                                paths.iter().map(|p| (p.parent(), p.file_name())).collect();
                            for d in &mut index.drives {
                                d.files.retain(|f| {
                                    !keys.contains(&(
                                        Some(f.parent.as_ref()),
                                        Some(f.name.as_os_str()),
                                    ))
                                });
                                d.status.files = d.files.len();
                            }
                            index.rebuild()
                        }
                    }
                    dirty = true;
                }
                if let Some(q) = query {
                    let reset = Filter {
                        chunk: 0,
                        ..q.clone()
                    } != Filter {
                        chunk: 0,
                        ..index.filter.clone()
                    };
                    index.filter = q;
                    if reset {
                        index.rebuild()
                    }
                    last = Instant::now() - Duration::from_secs(1)
                }
                if dirty && last.elapsed() >= Duration::from_millis(250) {
                    let mut value = index.snapshot();
                    value.revision = revision;
                    *out.lock().unwrap() = Some(value);
                    last = Instant::now();
                    dirty = false;
                }
                if let Ok(batch) = batches.recv_timeout(Duration::from_millis(40)) {
                    index.append(batch);
                    dirty = true;
                }
            }
        });
        Self {
            tx,
            latest,
            revision: 0,
        }
    }
}
struct Drive {
    vol: Volume,
    files: Vec<File>,
    control: Arc<AtomicU8>,
    status: Progress,
}
struct Index {
    drives: Vec<Drive>,
    order: BTreeSet<(Reverse<u64>, usize, usize)>,
    filter: Filter,
    bounds: Arc<HashSet<PathBuf>>,
}
struct Batch {
    drive: usize,
    control: Arc<AtomicU8>,
    files: Vec<File>,
    errors: usize,
    last: String,
    done: bool,
}
impl Index {
    fn new(vols: Vec<Volume>, filter: Filter) -> Self {
        let mut roots: HashSet<_> = vols
            .iter()
            .filter(|v| v.kind != Kind::Offline)
            .flat_map(|v| std::iter::once(v.root.clone()).chain(v.aliases.clone()))
            .collect();
        if vols.iter().any(|v| v.fs == "Folder") {
            for v in platform::mounts() {
                roots.insert(v.root);
                roots.extend(v.aliases)
            }
        }
        let drives = vols
            .into_iter()
            .map(|vol| Drive {
                vol,
                files: vec![],
                control: Arc::default(),
                status: Progress::default(),
            })
            .collect();
        Self {
            drives,
            order: BTreeSet::new(),
            bounds: Arc::new(roots),
            filter,
        }
    }
    fn sync_mounts(&mut self, vols: Vec<Volume>, tx: &SyncSender<Batch>) {
        self.bounds = Arc::new(
            vols.iter()
                .filter(|v| v.kind != Kind::Offline)
                .flat_map(|v| std::iter::once(v.root.clone()).chain(v.aliases.clone()))
                .collect(),
        );
        for (i, vol) in vols.into_iter().enumerate() {
            if let Some(d) = self.drives.get_mut(i) {
                if d.vol.kind == vol.kind && d.vol.fs == vol.fs && d.vol.aliases == vol.aliases {
                    continue;
                }
                d.control.store(2, Relaxed);
                self.order.retain(|(_, id, _)| *id != i);
                d.files = vec![];
                d.status = Progress::default();
                d.vol = vol;
            } else {
                self.drives.push(Drive {
                    vol,
                    files: vec![],
                    control: Arc::default(),
                    status: Progress::default(),
                });
            }
            if self.drives[i].vol.kind == Kind::Local {
                self.start(i, tx.clone())
            }
        }
    }
    fn start(&mut self, i: usize, tx: SyncSender<Batch>) {
        let d = &mut self.drives[i];
        if matches!(d.vol.kind, Kind::Virtual | Kind::Offline) {
            return;
        }
        d.control.store(2, Relaxed);
        d.control = Arc::default();
        if !d.files.is_empty() {
            self.order.retain(|(_, id, _)| *id != i);
            d.files.clear()
        }
        d.status = Progress {
            state: State::Scanning,
            ..Default::default()
        };
        let ctrl = d.control.clone();
        let root = d.vol.root.clone();
        let bounds = self.bounds.clone();
        thread::spawn(move || walk(root, i, ctrl, bounds, tx));
    }
    fn append(&mut self, b: Batch) {
        let d = &mut self.drives[b.drive];
        if !Arc::ptr_eq(&b.control, &d.control) || d.control.load(Relaxed) == 2 {
            return;
        }
        for f in b.files {
            if self.filter.matches(&f) {
                self.order
                    .insert((Reverse(f.size()), b.drive, d.files.len()));
            }
            d.files.push(f)
        }
        d.status.files = d.files.len();
        d.status.skipped = b.errors;
        d.status.last_error = b.last;
        if b.done {
            d.status.state = State::Finished
        }
    }
    fn rebuild(&mut self) {
        self.order.clear();
        for (i, d) in self.drives.iter().enumerate() {
            for (j, f) in d.files.iter().enumerate() {
                if self.filter.matches(f) {
                    self.order.insert((Reverse(f.size()), i, j));
                }
            }
        }
    }
    fn snapshot(&self) -> Snapshot {
        let count = self.order.len();
        let chunk = self.filter.chunk.min(count.saturating_sub(1) / CHUNK);
        let rows = self
            .order
            .iter()
            .skip(chunk * CHUNK)
            .take(CHUNK)
            .map(|(_, i, j)| self.drives[*i].files[*j].clone())
            .collect();
        Snapshot {
            revision: 0,
            rows,
            count,
            progress: self.drives.iter().map(|d| d.status.clone()).collect(),
            filter: Filter {
                chunk,
                ..self.filter.clone()
            },
        }
    }
}
fn walk(
    root: PathBuf,
    drive: usize,
    control: Arc<AtomicU8>,
    bounds: Arc<HashSet<PathBuf>>,
    tx: SyncSender<Batch>,
) {
    let mut files = Vec::with_capacity(1024);
    let mut errors = 0;
    let mut last = String::new();
    let mut clock = Instant::now();
    macro_rules! send {
        ($done:expr) => {{
            if tx
                .send(Batch {
                    drive,
                    control: control.clone(),
                    files: std::mem::take(&mut files),
                    errors,
                    last: last.clone(),
                    done: $done,
                })
                .is_err()
            {
                return;
            }
            clock = Instant::now();
        }};
    }
    macro_rules! fail {
        ($p:expr,$e:expr) => {{
            errors += 1;
            last = format!("{} — {}", $p.display(), $e);
        }};
    }
    let mut dev = None;
    let root_hidden = root
        .file_name()
        .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."));
    let mut stack = vec![(root.clone(), root_hidden)];
    while let Some((dir, inherited)) = stack.pop() {
        if control.load(Relaxed) == 2 {
            return;
        }
        let metadata = match fs::symlink_metadata(&dir) {
            Ok(m) if platform::safe_directory(&dir, &m) && (dir == root || !platform::skip(&m)) => {
                m
            }
            Ok(_) => continue,
            Err(e) => {
                fail!(dir, e);
                continue;
            }
        };
        match platform::info(&dir, &metadata) {
            Ok(info) if dev.is_none() => dev = Some(info.device),
            Ok(info) if Some(info.device) != dev => continue,
            Err(e) => {
                fail!(dir, e);
                continue;
            }
            _ => {}
        }
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) => {
                fail!(dir, e);
                continue;
            }
        };
        let parent: Arc<Path> = dir.as_path().into();
        for ent in entries {
            while control.load(Relaxed) == 1 {
                thread::sleep(Duration::from_millis(75))
            }
            if control.load(Relaxed) == 2 {
                return;
            }
            if files.len() >= 2048 || clock.elapsed() >= Duration::from_millis(175) {
                send!(false)
            }
            let ent = match ent {
                Ok(e) => e,
                Err(e) => {
                    fail!(dir, e);
                    continue;
                }
            };
            let path = ent.path();
            if bounds.contains(&path) {
                continue;
            }
            let m = match ent.metadata() {
                Ok(m) => m,
                Err(e) => {
                    fail!(path, e);
                    continue;
                }
            };
            if platform::skip(&m) {
                continue;
            }
            let name = ent.file_name();
            let hidden =
                inherited || name.as_encoded_bytes().starts_with(b".") || platform::hidden(&m);
            if m.is_dir() {
                if matches!(
                    name.to_str(),
                    Some(".Trashes" | ".Trash" | "$RECYCLE.BIN" | ".Spotlight-V100" | ".fseventsd")
                ) {
                    continue;
                }
                stack.push((path, hidden));
            } else if m.is_file() && m.len() != 0 {
                let info = match platform::info(&path, &m) {
                    Ok(i) => i,
                    Err(e) => {
                        fail!(path, e);
                        continue;
                    }
                };
                if let Some(d) = dev
                    && info.device != d
                {
                    continue;
                }
                files.push(File::new(parent.clone(), name, drive, info, &m, hidden));
            }
        }
    }
    let _ = tx.send(Batch {
        drive,
        control,
        files,
        errors,
        last,
        done: true,
    });
}

#[cfg(test)]
#[test]
#[ignore = "Allocates one million synthetic file records"]
fn million_record_index() {
    let mut index = Index::new(
        vec![Volume {
            fs: "synthetic".into(),
            ..Volume::folder("test".into())
        }],
        Filter::default(),
    );
    let parent: Arc<Path> = Path::new("test").into();
    for batch in 0..500 {
        let files = (0..2000)
            .map(|i| {
                let n = batch * 2000 + i + 1;
                File {
                    parent: parent.clone(),
                    name: format!("clip-{n}.mov").into(),
                    drive: 0,
                    info: platform::Info {
                        device: 1,
                        inode: n,
                        links: 1,
                        allocated: n * 4096,
                    },
                    logical: n * 4096,
                    modified: None,
                    hidden: n % 2 == 0,
                    kind: crate::files::Type::Video,
                }
            })
            .collect();
        index.append(Batch {
            drive: 0,
            control: index.drives[0].control.clone(),
            files,
            errors: 0,
            last: String::new(),
            done: batch == 499,
        });
        if batch == 0 {
            assert_eq!(index.snapshot().count, 2000);
        }
    }
    let first = index.snapshot();
    assert_eq!(first.count, 1_000_000);
    assert_eq!(first.rows.len(), CHUNK);
    assert_eq!(first.rows[0].size(), 4_096_000_000);
    index.filter.hidden = true;
    index.filter.query = "clip-1000000.mov".into();
    index.rebuild();
    let filtered = index.snapshot();
    assert_eq!(filtered.count, 1);
    assert_eq!(filtered.rows[0].info.inode, 1_000_000);
}
