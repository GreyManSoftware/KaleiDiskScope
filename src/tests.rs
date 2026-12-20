use super::*;
use std::{fs, thread, time::Instant};

fn row(path: &Path) -> File {
    let m = fs::symlink_metadata(path).unwrap();
    File::new(
        path.parent().unwrap().into(),
        path.file_name().unwrap().into(),
        0,
        platform::info(path, &m).unwrap(),
        &m,
        false,
    )
}
fn wait_for(e: &Engine, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let limit = Instant::now() + Duration::from_secs(10);
    while Instant::now() < limit {
        if let Some(s) = e.poll()
            && ok(&s)
        {
            return s;
        }
        thread::sleep(Duration::from_millis(15))
    }
    panic!("No matching snapshot published")
}
#[test]
fn stream_search_hidden_ancestors_and_rescan() {
    let root = tempfile::tempdir().unwrap();
    let hidden = root.path().join(".invisible").join("nested");
    fs::create_dir_all(&hidden).unwrap();
    fs::write(hidden.join("big.MOV"), vec![5; 210_000]).unwrap();
    fs::write(root.path().join("small.zip"), vec![9; 14_000]).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.path(), hidden.join("loop")).unwrap();
    let mut e = Engine::new(
        vec![files::custom_volume(root.path()).unwrap()],
        Filter::default(),
    );
    e.send(Request::Start(0));
    let s = wait_for(&e, |s| s.progress[0].state == State::Finished);
    assert_eq!(s.count, 2);
    assert!(s.rows[0].size() >= s.rows[1].size());
    assert_eq!(s.rows[0].kind, Type::Video);
    let q = Filter {
        hidden: true,
        query: "nested".into(),
        ..Filter::default()
    };
    e.send(Request::Query(q.clone()));
    let s = wait_for(&e, |s| s.filter == q);
    assert_eq!(s.count, 1);
    assert_eq!(s.rows[0].name, "big.MOV");
    fs::write(hidden.join("second.zip"), b"new").unwrap();
    e.send(Request::Start(0));
    assert_eq!(
        wait_for(&e, |s| s.progress[0].state == State::Finished
            && s.count == 2)
        .progress[0]
            .files,
        3
    );
}
#[test]
fn nested_scan_roots_are_not_double_counted() {
    let root = tempfile::tempdir().unwrap();
    let sub = root.path().join("mount");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("archive"), b"x").unwrap();
    fs::write(root.path().join("file"), b"y").unwrap();
    let mut e = Engine::new(
        vec![
            files::custom_volume(root.path()).unwrap(),
            files::custom_volume(&sub).unwrap(),
        ],
        Filter::default(),
    );
    e.send(Request::Start(0));
    e.send(Request::Start(1));
    let s = wait_for(&e, |s| {
        s.progress.iter().all(|p| p.state == State::Finished)
    });
    assert_eq!(s.count, 2);
    assert_ne!(s.rows[0].drive, s.rows[1].drive);
}
#[test]
fn hard_links_counted_only_once_and_only_as_a_set() {
    let root = tempfile::tempdir().unwrap();
    let a = root.path().join("first");
    let b = root.path().join("second");
    fs::write(&a, vec![7; 65536]).unwrap();
    fs::hard_link(&a, &b).unwrap();
    let (f, g) = (row(&a), row(&b));
    assert_eq!(estimate([&f]), 0);
    assert_eq!(estimate([&f, &f]), 0);
    assert_eq!(estimate([&g, &f, &g]), f.size());
}
#[test]
fn changed_file_is_rejected_before_trash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("original");
    fs::write(&path, b"old").unwrap();
    let f = row(&path);
    assert!(f.validate().is_ok());
    fs::write(&path, b"updated").unwrap();
    assert!(f.validate().is_err());
    assert_eq!(fs::read(path).unwrap(), b"updated");
}
#[cfg(unix)]
#[test]
fn symlink_substitution_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("item");
    let b = dir.path().join("moved");
    fs::write(&a, b"old").unwrap();
    let f = row(&a);
    fs::rename(&a, &b).unwrap();
    std::os::unix::fs::symlink(&b, &a).unwrap();
    assert!(f.validate().is_err());
}
#[test]
fn signature_and_extension_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("document.jpg");
    fs::write(&path, b"%PDF-1.7\n0123456789").unwrap();
    let desc = row(&path).identify().unwrap();
    assert!(desc.contains("application/pdf") && desc.contains("image/jpeg"));
}
#[test]
fn mounted_volumes_have_paths() {
    let v = platform::mounts();
    assert!(v.iter().any(|v| v.root.is_absolute()));
}
#[test]
fn shared_state_survives_view_changes() {
    let mut a = App::new_demo();
    let _ = a.update(Msg::Hidden);
    let _ = a.update(Msg::Pick(1));
    let _ = a.update(Msg::Toggle);
    let p = a.selected.as_ref().unwrap().path();
    let total = estimate(&a.queue);
    for m in Mode::ALL {
        let _ = a.update(Msg::View(m));
        assert_eq!(a.mode, m);
        assert_eq!(a.queue.len(), 3);
        assert_eq!(estimate(&a.queue), total);
        assert_eq!(a.selected.as_ref().unwrap().path(), p);
        assert!(a.filter.hidden);
    }
    let _ = a.update(Msg::Panel(Panel::Confirm));
    let _ = a.update(Msg::Delete);
    assert!(!a.busy);
    assert_eq!(a.queue.len(), 3);
}
#[test]
#[ignore = "Runs the desktop Trash service on one newly generated test file"]
fn desktop_trash_disposable_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .canonicalize()
        .unwrap()
        .join("KaleiDiskScope disposable test.txt");
    fs::write(&path, b"Disposable KaleiDiskScope test file").unwrap();
    let f = row(&path);
    f.trash().unwrap();
    assert!(!path.exists());
}
