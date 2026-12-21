//! Mount discovery, file identity and desktop operations.
#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
use std::process::Command;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Local,
    Remote,
    System,
    #[cfg_attr(windows, allow(dead_code))]
    Virtual,
    Offline,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub root: PathBuf,
    pub name: String,
    pub fs: String,
    pub kind: Kind,
    pub total: u64,
    pub free: u64,
    pub readonly: bool,
    pub aliases: Vec<PathBuf>,
}
impl Volume {
    pub fn folder(path: PathBuf) -> Self {
        Self {
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into(),
            root: path,
            fs: "Folder".into(),
            kind: Kind::Local,
            total: 0,
            free: 0,
            readonly: false,
            aliases: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub device: u64,
    pub inode: u64,
    pub links: u64,
    pub allocated: u64,
}
#[cfg(unix)]
pub fn info(_: &Path, m: &fs::Metadata) -> io::Result<Info> {
    use std::os::unix::fs::MetadataExt;
    Ok(Info {
        device: m.dev(),
        inode: m.ino(),
        links: m.nlink(),
        allocated: m.blocks().saturating_mul(512),
    })
}
#[cfg(unix)]
pub fn hidden(m: &fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        m.st_flags() & libc::UF_HIDDEN != 0
    }
    #[cfg(target_os = "linux")]
    {
        let _ = m;
        false
    }
}
#[cfg(unix)]
pub fn skip(m: &fs::Metadata) -> bool {
    m.is_symlink()
}

pub fn safe_directory(path: &Path, metadata: &fs::Metadata) -> bool {
    if !metadata.is_dir() {
        return false;
    }
    #[cfg(windows)]
    if skip(metadata) {
        return mounted_folder(path);
    }
    #[cfg(unix)]
    let _ = path;
    !skip(metadata)
}

#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let r = Command::new("/usr/bin/open").arg("-R").arg(path).status();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut arg = std::ffi::OsString::from("/select,\"");
        arg.push(path);
        arg.push("\"");
        return Command::new("explorer.exe")
            .raw_arg(arg)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    };
    #[cfg(target_os = "linux")]
    let r = {
        use std::os::unix::ffi::OsStrExt;
        let uri = format!(
            "file://{}",
            path.as_os_str()
                .as_bytes()
                .iter()
                .map(|b| match b {
                    b'/' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' | b'.' =>
                        (*b as char).to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect::<String>()
        );
        if Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.freedesktop.FileManager1",
                "--object-path",
                "/org/freedesktop/FileManager1",
                "--method",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("['{uri}']"),
                "",
            ])
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return Ok(());
        }
        Command::new("xdg-open")
            .arg(path.parent().ok_or("No parent folder")?)
            .status()
    };
    #[cfg(unix)]
    if r.map_err(|e| e.to_string())?.success() {
        Ok(())
    } else {
        Err("File manager could not reveal this file".into())
    }
}
