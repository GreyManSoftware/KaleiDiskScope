use super::*;
use std::{
    collections::HashMap,
    ffi::{CString, OsString},
    os::unix::ffi::OsStringExt,
};
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut it = s.iter().copied();
    while let Some(b) = it.next() {
        if b == b'\\' {
            let n = it.by_ref().take(3).fold(0u8, |n, b| {
                n.wrapping_mul(8).wrapping_add(b.wrapping_sub(b'0'))
            });
            out.push(n)
        } else {
            out.push(b)
        }
    }
    out
}
pub fn mounts() -> Vec<Volume> {
    let mut vols: Vec<Volume> = vec![];
    let mut seen: HashMap<_, usize> = HashMap::new();
    for line in fs::read("/proc/self/mountinfo")
        .unwrap_or_default()
        .split(|b| *b == 10)
    {
        let parts: Vec<_> = line.split(|b| *b == 32).collect();
        let Some(fs) = parts
            .iter()
            .position(|p| *p == b"-")
            .and_then(|i| parts.get(i + 1))
        else {
            continue;
        };
        if parts.len() < 7 {
            continue;
        }
        let fs = String::from_utf8_lossy(fs).into_owned();
        let bytes = unescape(parts[4]);
        let root = PathBuf::from(OsString::from_vec(bytes.clone()));
        let key = (parts[2].to_vec(), parts[3].to_vec());
        if let Some(&n) = seen.get(&key) {
            vols[n].aliases.push(root);
            continue;
        }
        seen.insert(key, vols.len());
        let kind = match fs.as_str() {
            "proc" | "devtmpfs" | "sysfs" | "devpts" | "tmpfs" | "cgroup" | "cgroup2"
            | "pstore" | "securityfs" | "mqueue" | "debugfs" | "tracefs" | "autofs" | "bpf"
            | "configfs" | "fusectl" | "hugetlbfs" | "ramfs" | "nsfs" | "binfmt_misc"
            | "fuse.portal" => Kind::Virtual,
            "nfs" | "nfs4" | "cifs" | "smb3" | "9p" | "ceph" | "fuse.sshfs" => Kind::Remote,
            t if t.starts_with("fuse.") => Kind::Remote,
            "squashfs" | "efivarfs" => Kind::System,
            _ => Kind::Local,
        };
        let mut v = Volume::folder(root);
        v.kind = kind;
        v.fs = fs;
        v.readonly = parts[5].split(|b| *b == b',').any(|s| s == b"ro");
        if kind != Kind::Remote
            && let Ok(c) = CString::new(bytes)
        {
            let mut st = std::mem::MaybeUninit::uninit();
            if unsafe { libc::statvfs(c.as_ptr(), st.as_mut_ptr()) } == 0 {
                let st = unsafe { st.assume_init() };
                v.total = st.f_blocks.saturating_mul(st.f_frsize);
                v.free = st.f_bavail.saturating_mul(st.f_frsize);
            }
        }
        vols.push(v)
    }
    vols
}
pub fn trash(path: &Path) -> Result<(), String> {
    let r = Command::new("gio")
        .args(["trash", "--"])
        .arg(path)
        .output()
        .map_err(|e| format!("GIO unavailable: {e}"))?;
    if r.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&r.stderr).trim().to_owned())
    }
}
