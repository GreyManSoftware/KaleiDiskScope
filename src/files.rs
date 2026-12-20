use crate::platform::{self, Info, Volume};
use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Type {
    #[default]
    All,
    Video,
    Disk,
    Archive,
    Data,
    Audio,
    Image,
    Other,
}
impl Type {
    pub const TYPES: [Self; 7] = [
        Self::Video,
        Self::Disk,
        Self::Archive,
        Self::Data,
        Self::Audio,
        Self::Image,
        Self::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All types",
            Self::Video => "Video",
            Self::Disk => "Disk image",
            Self::Archive => "Archive",
            Self::Data => "Data",
            Self::Audio => "Audio",
            Self::Image => "Image",
            Self::Other => "Other",
        }
    }
    pub fn classify(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "vhd" | "vhdx" | "iso" | "img" | "dmg" | "vmdk" | "vdi" | "qcow" | "qcow2"
            | "sparseimage" | "rawdisk" => Self::Disk,
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "zst" | "bz2" | "xz" | "cab" | "pkg"
            | "jar" | "war" | "deb" | "rpm" => Self::Archive,
            "db" | "sqlite" | "sqlite3" | "bak" | "sql" | "bin" | "safetensors" | "gguf" | "pt"
            | "cache" | "parquet" | "csv" | "log" | "dat" | "json" | "pkl" => Self::Data,
            "mxf" | "webm" | "mkv" | "mov" | "mp4" | "m4v" | "avi" | "mts" | "wmv" | "mpg"
            | "mpeg" | "flv" | "ts" => Self::Video,
            "aiff" | "aif" | "ogg" | "wav" | "mp3" | "m4a" | "aac" | "flac" | "opus" => Self::Audio,
            "dng" | "cr2" | "nef" | "heic" | "jpg" | "jpeg" | "png" | "gif" | "svg" | "tiff"
            | "bmp" | "psd" | "webp" | "avif" => Self::Image,
            _ => Self::Other,
        }
    }
}
impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}
#[derive(Clone, Debug)]
pub struct File {
    pub parent: Arc<Path>,
    pub name: OsString,
    pub drive: usize,
    pub info: Info,
    pub logical: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
    pub kind: Type,
}
impl File {
    pub fn new(
        parent: Arc<Path>,
        name: OsString,
        drive: usize,
        info: Info,
        m: &fs::Metadata,
        hidden: bool,
    ) -> Self {
        Self {
            parent,
            kind: Type::classify(Path::new(&name)),
            name,
            drive,
            info,
            logical: m.len(),
            modified: m.modified().ok(),
            hidden,
        }
    }
    pub fn path(&self) -> PathBuf {
        self.parent.join(&self.name)
    }
    pub fn size(&self) -> u64 {
        self.info.allocated
    }
    pub fn same(&self, b: &Self) -> bool {
        self.name == b.name && self.parent == b.parent
    }
    pub fn display(&self) -> String {
        self.name.to_string_lossy().into_owned()
    }
    pub fn date(&self) -> String {
        self.modified
            .map(|t| {
                chrono::DateTime::<chrono::Local>::from(t)
                    .format("%d %b %Y %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "Unknown".into())
    }
    pub fn protection(&self) -> Option<&'static str> {
        if self.info.inode == 0 || self.info.links == 0 || self.modified.is_none() {
            return Some("Cannot verify file identity");
        }
        let path = self.path();
        #[cfg(target_os = "macos")]
        let path = path
            .strip_prefix("/System/Volumes/Data")
            .map(|p| Path::new("/").join(p))
            .unwrap_or(path);
        #[cfg(unix)]
        if [
            "/System",
            "/bin",
            "/sbin",
            "/usr",
            "/boot",
            "/etc",
            "/dev",
            "/proc",
            "/sys",
            "/private/var/vm",
            "/private/var/db",
            "/Library/Apple",
            "/var/lib",
            "/Applications",
        ]
        .iter()
        .any(|p| path.starts_with(p))
        {
            return Some("System-managed location");
        }
        for part in path.components() {
            let s = part.as_os_str().to_string_lossy().to_ascii_lowercase();
            if matches!(
                s.as_str(),
                ".trash" | ".trashes" | "$recycle.bin" | "system volume information"
            ) || s.starts_with(".trash-")
                || s.ends_with(".app")
                || s.ends_with(".photoslibrary")
                || s.ends_with(".bundle")
                || s.ends_with(".framework")
            {
                return Some("Protected package or Trash");
            }
            #[cfg(windows)]
            if matches!(
                s.as_str(),
                "windows"
                    | "program files"
                    | "program files (x86)"
                    | "programdata"
                    | "hiberfil.sys"
                    | "pagefile.sys"
                    | "swapfile.sys"
            ) {
                return Some("System-managed location");
            }
        }
        if path.to_string_lossy().contains("/.local/share/Trash/") {
            return Some("Already in Trash");
        }
        None
    }
    pub fn validate(&self) -> Result<(), String> {
        let p = self.path();
        for a in self.parent.ancestors() {
            let m = fs::symlink_metadata(a).map_err(|e| e.to_string())?;
            if !platform::safe_directory(a, &m) {
                return Err("Parent path changed".into());
            }
        }
        let m = fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
        if !m.is_file()
            || platform::skip(&m)
            || m.len() != self.logical
            || m.modified().ok() != self.modified
            || platform::info(&p, &m).map_err(|e| e.to_string())? != self.info
        {
            return Err("File changed since scan. Rescan and review.".into());
        }
        Ok(())
    }
    pub fn trash(&self) -> Result<(), String> {
        if let Some(s) = self.protection() {
            return Err(s.into());
        }
        self.validate()?;
        platform::trash(&self.path())
    }
    pub fn identify(&self) -> Result<String, String> {
        self.validate()?;
        // Windows reparse points and recall-on-access files are excluded during scanning.
        // A small local NTFS file can legitimately be resident in the MFT.
        #[cfg(unix)]
        if self.logical > 0 && self.size() == 0 {
            return Err("Skipped a possible cloud placeholder".into());
        }
        let mut buf = Vec::new();
        fs::File::open(self.path())
            .and_then(|f| f.take(8192).read_to_end(&mut buf))
            .map_err(|e| e.to_string())?;
        let guess = mime_guess::from_path(&self.name).first_raw();
        match infer::get(&buf) {
            Some(t) if guess.is_some_and(|s| s != t.mime_type()) => Ok(format!(
                "Header {} · extension suggests {}",
                t.mime_type(),
                guess.unwrap()
            )),
            Some(t) => Ok(format!("Header identifies {}", t.mime_type())),
            None => Ok("File header not recognized".into()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub drive: Option<usize>,
    pub hidden: bool,
    pub kind: Type,
    pub min: u64,
    pub days: u64,
    pub query: String,
    pub folder: Option<PathBuf>,
    pub chunk: usize,
}
impl Filter {
    pub fn matches(&self, f: &File) -> bool {
        self.drive.is_none_or(|n| f.drive == n)
            && (!self.hidden || f.hidden)
            && (self.kind == Type::All || self.kind == f.kind)
            && f.size() >= self.min
            && (self.days == 0
                || f.modified
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|d| d >= Duration::from_secs(self.days * 86400)))
            && self.folder.as_ref().is_none_or(|p| f.parent.starts_with(p))
            && (self.query.is_empty()
                || f.path()
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(&self.query))
    }
}
pub fn estimate<'a>(files: impl IntoIterator<Item = &'a File>) -> u64 {
    let mut links = HashMap::new();
    let mut total = 0u64;
    let mut seen = HashSet::new();
    for f in files {
        if !seen.insert((&f.parent, &f.name)) {
            continue;
        }
        let info = f.info;
        let count = links.entry((info.device, info.inode)).or_insert(0);
        *count += 1;
        if *count == info.links && info.inode != 0 {
            total = total.saturating_add(f.size())
        }
    }
    total
}
pub fn custom_volume(path: &Path) -> io::Result<Volume> {
    let root = path.canonicalize()?;
    if !root.is_dir() {
        return Err(io::Error::other("Expected a directory"));
    }
    Ok(Volume::folder(root))
}
