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

#[test]
fn range_queue_and_offline_drive_keep_their_identity() {
    let mut app = App::new_demo();
    let _ = app.update(Msg::Shift(true));
    let _ = app.update(Msg::Pick(4));
    let _ = app.update(Msg::Shift(false));
    assert_eq!(app.queue.len(), 5);
    let roots: Vec<_> = app.queue.iter().map(File::path).collect();
    let initial = app.volumes.clone();
    app.sync_mounts(vec![initial[2].clone(), initial[0].clone()]);
    assert_eq!(app.volumes[1].kind, Kind::Offline);
    assert_eq!(app.queue.iter().map(File::path).collect::<Vec<_>>(), roots);
    assert!(
        app.queue
            .iter()
            .filter(|f| f.drive == 1)
            .all(|f| app.locked(f).is_some())
    );
    app.sync_mounts(initial);
    assert!(app.queue.iter().all(|f| app.locked(f).is_none()));
}

#[test]
fn drive_removal_and_reconnect_drop_stale_rows() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    fs::write(a.path().join("alpha"), b"one").unwrap();
    fs::write(b.path().join("beta"), b"two").unwrap();
    let a = files::custom_volume(a.path()).unwrap();
    let b = files::custom_volume(b.path()).unwrap();
    let mut e = Engine::new(vec![a.clone()], Filter::default());
    e.send(Request::Start(0));
    e.send(Request::Mounts(vec![a.clone(), b.clone()]));
    wait_for(&e, |s| s.count == 2);
    e.send(Request::Mounts(vec![
        Volume {
            kind: Kind::Offline,
            ..a.clone()
        },
        b.clone(),
    ]));
    let left = wait_for(&e, |s| s.revision == 3 && s.count == 1);
    assert_eq!(left.rows[0].name, "beta");
    e.send(Request::Mounts(vec![a, b]));
    wait_for(&e, |s| s.revision == 4 && s.count == 2);
}
#[test]
fn paged_results_follow_filters_and_stop_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..CHUNK + 3 {
        fs::write(dir.path().join(format!("{i}.zip")), b"payload").unwrap()
    }
    let mut e = Engine::new(
        vec![files::custom_volume(dir.path()).unwrap()],
        Filter::default(),
    );
    e.send(Request::Start(0));
    let first = wait_for(&e, |s| s.count == CHUNK + 3);
    assert_eq!(first.rows.len(), CHUNK);
    e.send(Request::Query(Filter {
        chunk: 9,
        ..Filter::default()
    }));
    let last = wait_for(&e, |s| s.revision == 2);
    assert_eq!(last.filter.chunk, 1);
    assert_eq!(last.rows.len(), 3);
    assert!(
        last.rows
            .iter()
            .all(|r| !first.rows.iter().any(|f| r.same(f)))
    );
}

#[test]
fn phone_proposal_requires_explicit_review() {
    let mut app = App::new_demo();
    let initial = app.queue.len();
    app.suggested = vec![
        app.data.rows[0].clone(),
        app.data.rows[0].clone(),
        app.queue[0].clone(),
    ];
    let _ = app.update(Msg::Panel(Panel::Companion));
    assert_eq!(app.queue.len(), initial);
    let _ = app.update(Msg::Accept);
    assert_eq!(app.queue.len(), initial + 1);
    assert_eq!(app.panel, Panel::Review);
    assert!(!app.busy);
}

#[test]
#[ignore = "Requires a running iOS simulator with the Debug app installed"]
fn simulator_round_trip() {
    let mut app = App::new_demo();
    app.panel = Panel::Companion;
    let _ = app.update(Msg::Share(std::net::Ipv4Addr::LOCALHOST));
    let code = &app.sharing.as_ref().unwrap().code;
    let status = std::process::Command::new("xcrun")
        .args([
            "simctl",
            "launch",
            "--terminate-running-process",
            &std::env::var("KDS_SIM").unwrap(),
            "com.greymansoftware.kaleidiskscope",
            "--test-pair",
            code,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let end = Instant::now() + Duration::from_secs(30);
    while app.sharing.is_some() && Instant::now() < end {
        thread::sleep(Duration::from_millis(100));
        let _ = app.update(Msg::Tick);
    }
    assert_eq!(app.suggested.len(), 1);
    assert!(app.suggested[0].same(&app.data.rows[0]));
    assert_eq!(app.queue.len(), 2);
}

#[cfg(all(feature = "mac-app-store", target_os = "macos"))]
#[test]
fn store_waits_for_folder_permission() {
    for folder in [None, Some("/".into())] {
        let mut app = App::init(folder, false, Mode::Prism, None);
        assert_eq!(app.panel, Panel::Drives);
        assert!(app.custom && app.volumes.is_empty() && app.engine.is_none());
        let _ = app.update(Msg::PollMounts);
        assert!(!app.polling);
        let _ = app.view();
    }
}
