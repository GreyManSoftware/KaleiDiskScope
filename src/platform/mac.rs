use super::*;
use std::{ffi::CStr, os::unix::ffi::OsStrExt};
pub fn mounts() -> Vec<Volume> {
    let mut volumes = vec![];
    // Copy into caller-owned storage. getmntinfo's static buffer is not thread-safe.
    let flags = libc::MNT_NOWAIT;
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, flags) };
    if count < 0 {
        return volumes;
    }
    let mut buf: Vec<libc::statfs> = Vec::with_capacity(count as usize + 32);
    let len = unsafe {
        libc::getfsstat(
            buf.as_mut_ptr(),
            (buf.capacity() * size_of::<libc::statfs>()) as i32,
            flags,
        )
    };
    if len < 0 {
        return volumes;
    }
    unsafe { buf.set_len((len as usize).min(buf.capacity())) }
    for m in &buf {
        let path = unsafe { CStr::from_ptr(m.f_mntonname.as_ptr()) };
        let root = PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes()));
        let fs = unsafe { CStr::from_ptr(m.f_fstypename.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        let ro = m.f_flags & libc::MNT_RDONLY as u32 != 0;
        let data = root == Path::new("/System/Volumes/Data");
        let kind = if matches!(fs.as_str(), "autofs" | "devfs" | "fdesc" | "volfs") {
            Kind::Virtual
        } else if m.f_flags & libc::MNT_LOCAL as u32 == 0 {
            Kind::Remote
        } else if !data
            && (root.starts_with("/System")
                || root.starts_with("/private/var")
                || root.starts_with("/Library/Developer/CoreSimulator")
                || (root == Path::new("/") && ro))
        {
            Kind::System
        } else {
            Kind::Local
        };
        let name = if data {
            "Macintosh HD · Data".into()
        } else {
            root.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Macintosh HD".into())
        };
        volumes.push(Volume {
            root,
            name,
            fs,
            kind,
            readonly: ro,
            aliases: vec![],
            total: m.f_blocks * m.f_bsize as u64,
            free: m.f_bavail * m.f_bsize as u64,
        });
    }
    volumes
}
pub fn trash(path: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSURL};
    let url = NSURL::from_file_path(path).ok_or("Invalid path")?;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| e.to_string())
}

#[cfg(feature = "mac-app-store")]
pub fn choose_folders() -> Vec<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    let panel = NSOpenPanel::openPanel(MainThreadMarker::new().expect("UI thread"));
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(true);
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    panel
        .URLs()
        .iter()
        .filter_map(|url| url.to_file_path())
        .collect()
}

#[cfg(feature = "mac-app-store")]
pub fn reveal(path: &Path) -> Result<(), String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSArray, NSURL};
    let url = NSURL::from_file_path(path).ok_or("Invalid path")?;
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_slice(&[&*url]));
    Ok(())
}
