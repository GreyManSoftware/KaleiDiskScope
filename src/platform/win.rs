use super::*;
use std::{
    ffi::OsString,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
};
use windows::{
    Win32::{
        Foundation::{E_ABORT, HANDLE},
        Storage::FileSystem::*,
        System::Com::*,
        UI::Shell::*,
    },
    core::{HRESULT, PCWSTR, Ref, implement},
};
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
fn value(v: &[u16]) -> OsString {
    OsString::from_wide(v.split(|c| *c == 0).next().unwrap_or_default())
}
pub fn mounts() -> Vec<Volume> {
    let mut out: Vec<Volume> = vec![];
    let mut roots = vec![];
    unsafe {
        let mut guid = [0; 1024];
        if let Ok(h) = FindFirstVolumeW(&mut guid) {
            loop {
                let mut len = 0;
                let name = PCWSTR(guid.as_ptr());
                let _ = GetVolumePathNamesForVolumeNameW(name, None, &mut len);
                let mut paths = vec![0; len as usize];
                if len > 0
                    && GetVolumePathNamesForVolumeNameW(name, Some(&mut paths), &mut len).is_ok()
                {
                    let names: Vec<_> = paths
                        .split(|b| *b == 0)
                        .filter(|s| !s.is_empty())
                        .map(|p| PathBuf::from(OsString::from_wide(p)))
                        .collect();
                    if !names.is_empty() {
                        roots.push(names)
                    }
                }
                if FindNextVolumeW(h, &mut guid).is_err() {
                    break;
                }
            }
            let _ = FindVolumeClose(h);
        }
        let mask = GetLogicalDrives();
        for i in 0..26 {
            let root = PathBuf::from(format!("{}:\\", (b'A' + i) as char));
            if mask & (1 << i) != 0 && !roots.iter().flatten().any(|p| p == &root) {
                roots.push(vec![root]);
            }
        }
        for mut paths in roots {
            // Prefer the drive letter when a volume also has a folder mount.
            paths.sort_by_key(|p| p.components().count());
            let mut v = Volume::folder(paths.remove(0));
            v.aliases = paths;
            let w = wide(&v.root);
            let p = PCWSTR(w.as_ptr());
            v.kind = match GetDriveTypeW(p) {
                4 => Kind::Remote,
                2 | 3 | 5 | 6 => Kind::Local,
                _ => Kind::System,
            };
            v.fs = "Unknown".into();
            if v.kind != Kind::Remote {
                let mut label = [0; 256];
                let mut fs = [0; 256];
                let mut flags = 0;
                if GetVolumeInformationW(
                    p,
                    Some(&mut label),
                    None,
                    None,
                    Some(&mut flags),
                    Some(&mut fs),
                )
                .is_ok()
                {
                    v.fs = value(&fs).to_string_lossy().into_owned();
                    v.readonly = flags & 0x80000 != 0;
                    if label[0] != 0 {
                        v.name = format!("{} ({})", value(&label).to_string_lossy(), v.name)
                    }
                }
                let _ = GetDiskFreeSpaceExW(p, Some(&mut v.free), Some(&mut v.total), None);
            }
            out.push(v);
        }
    }
    out
}
pub fn hidden(m: &fs::Metadata) -> bool {
    m.file_attributes() & 0x2 != 0
}
pub fn skip(m: &fs::Metadata) -> bool {
    m.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0
}
pub fn mounted_folder(path: &Path) -> bool {
    let mut point = path.to_path_buf();
    point.push("");
    let mut volume = [0; 128];
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(wide(&point).as_ptr()), &mut volume).is_ok() }
}
pub fn info(p: &Path, m: &fs::Metadata) -> io::Result<Info> {
    let f = fs::OpenOptions::new()
        .access_mode(0x80)
        // Follow a checked volume mount only at its own scan root.
        .custom_flags(if m.is_dir() && skip(m) && mounted_folder(p) {
            0x02000000
        } else {
            0x00200000 | 0x02000000
        })
        .open(p)?;
    let mut attr = BY_HANDLE_FILE_INFORMATION::default();
    let mut standard = FILE_STANDARD_INFO::default();
    unsafe {
        let h = HANDLE(f.as_raw_handle());
        GetFileInformationByHandle(h, &mut attr)?;
        GetFileInformationByHandleEx(
            h,
            FileStandardInfo,
            (&raw mut standard).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )?;
    }
    Ok(Info {
        device: attr.dwVolumeSerialNumber as u64,
        inode: (attr.nFileIndexHigh as u64) << 32 | attr.nFileIndexLow as u64,
        links: attr.nNumberOfLinks as u64,
        allocated: standard.AllocationSize.max(0) as u64,
    })
}
// Reject shell operations that would bypass the Recycle Bin.
#[implement(IFileOperationProgressSink)]
struct RecycleOnly;
type ResultCode = windows_core::Result<()>;
type Item<'a> = Ref<'a, IShellItem>;
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RecycleOnly_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Item) -> ResultCode {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            Err(E_ABORT.into())
        } else {
            Ok(())
        }
    }
    fn PostDeleteItem(&self, _: u32, _: Item, hr: HRESULT, _: Item) -> ResultCode {
        hr.ok()
    }
    fn StartOperations(&self) -> ResultCode {
        Ok(())
    }
    fn FinishOperations(&self, hr: HRESULT) -> ResultCode {
        hr.ok()
    }
    fn PreRenameItem(&self, _: u32, _: Item, _: &PCWSTR) -> ResultCode {
        Err(E_ABORT.into())
    }
    fn PostRenameItem(&self, _: u32, _: Item, _: &PCWSTR, _: HRESULT, _: Item) -> ResultCode {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Item, _: Item, _: &PCWSTR) -> ResultCode {
        Err(E_ABORT.into())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Item,
        _: Item,
        _: &PCWSTR,
        _: HRESULT,
        _: Item,
    ) -> ResultCode {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Item, _: Item, _: &PCWSTR) -> ResultCode {
        Err(E_ABORT.into())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Item,
        _: Item,
        _: &PCWSTR,
        _: HRESULT,
        _: Item,
    ) -> ResultCode {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Item, _: &PCWSTR) -> ResultCode {
        Err(E_ABORT.into())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Item,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Item,
    ) -> ResultCode {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> ResultCode {
        Ok(())
    }
    fn ResetTimer(&self) -> ResultCode {
        Ok(())
    }
    fn PauseTimer(&self) -> ResultCode {
        Ok(())
    }
    fn ResumeTimer(&self) -> ResultCode {
        Ok(())
    }
}
pub fn trash(path: &Path) -> Result<(), String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let result = (|| -> ResultCode {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOF_ALLOWUNDO
                    | FOF_WANTNUKEWARNING
                    | FOF_NOERRORUI
                    | FOF_SILENT,
            )?;
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)?;
            let sink: IFileOperationProgressSink = RecycleOnly.into();
            op.DeleteItem(&item, &sink)?;
            op.PerformOperations()?;
            if op.GetAnyOperationsAborted()?.as_bool() {
                return Err(E_ABORT.into());
            }
            Ok(())
        })();
        CoUninitialize();
        result.map_err(|e| e.to_string())
    }
}
