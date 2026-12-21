# KaleiDiskScope

A native Rust disk explorer for macOS, Windows and Linux. Find large files across mounted drives, including files buried in hidden folders. Review a shared cleanup queue before moving anything to the system Trash.

![Prism with a hidden render selected and two sample files queued](docs/prism.png)

| Skyline | Orbit |
| --- | --- |
| ![Skyline with three drives](docs/skyline.png) | ![Orbit with a layer for each drive](docs/orbit.png) |
| Compare file sizes by height across drives. | See each file's share of the displayed data on its drive. |

Screenshots use the built-in sample dataset. The desktop UI uses Iced. SwiftUI hosts the iPhone and iPad interface. All platforms share a Rust renderer built with wgpu and a custom WGSL shader.

## iPhone and iPad

Explore your permitted Photos library and folders selected in Files, or use **Phone** on the desktop to share a temporary snapshot over Wi-Fi or a private VPN. The phone can propose a cleanup. Desktop files can only be removed after review and confirmation on the computer. See [mobile setup and privacy](ios/README.md).

<img src="docs/iphone.png" alt="Prism on iPhone" height="430"> <img src="docs/ipad.png" alt="Orbit on iPad" height="430">

### iPhone Duo

Use the bottom of the vertical toolbar to choose sources, change views, filter and review your queue. Fold or rotate the phone to reposition the chart and results without losing your selection. [Duo layout and simulator checks](ios/README.md#iphone-duo)

<img src="docs/duo-cover.png" alt="Duo cover display with the four actions at the bottom right" height="320"> <img src="docs/duo.png" alt="Duo inner display with Skyline beside the file list" height="320">

## Try it

Install stable Rust and the build tools for your platform. Run these commands from the repository root.

```sh
cargo run --locked --release -- --demo
cargo run --locked --release -- --folder .
cargo run --locked --release
```

- **Demo** loads synthetic files. File operations are disabled.
- **Folder mode** limits the scan to one directory tree. Replace `.` with your own folder.
- **Default mode** discovers mounts and starts read-only local scans. Use **All drives** for capacity, permission errors, scan controls and additional network or system scans. The inventory checks for attached and detached drives every 15 seconds. Use **Refresh mounts & rescan** to force an update.

On macOS, `bash packaging/macos.sh` builds `dist/KaleiDiskScope.app` and a zip archive. The local bundle uses an ad hoc signature. The [release guide](docs/RELEASE.md) covers the signed and notarized GitHub build, the sandboxed Mac App Store edition and the iPhone and iPad app. In the Mac App Store edition, use **Choose folders** to grant access to one or more folders or drives each session. On Windows use the MSVC Rust toolchain and Visual Studio C++ build tools. Linux needs a desktop graphics stack, a file manager and GIO for trash support. The graphics require a wgpu-compatible GPU. The file list also works independently of the visualization.

## Explore

- **1 · Prism** shows relative size as a sector of the visible files. **2 · Skyline** compares heights. **3 · Orbit** separates drives. Each view remembers its rotation and zoom for the session. Drag to rotate, scroll to zoom and click the circular arrow to reset.
- Click a shape or a ranked file. Use the up and down keys to move through files, Enter for details and Space to toggle queue membership. Escape closes a panel. Shift-click to queue the range from your current selection. Switch views without restarting the scan.
- Search paths, select a file type in the legend, or use the filter button to narrow by minimum allocated size and modification age. **Hidden only** includes files under hidden ancestors.
- **File details** shows the path, allocated and logical sizes, type, link count and modification date. Check a local file's header on demand or narrow the search to a parent folder. **Reveal** uses Finder, Explorer or the desktop file manager.
- The chart shows a window of up to 96 ranked results. Page through the list to advance it. Skyline and Orbit show up to four drive groups at once, following selection. Chart totals describe the displayed files. Drive capacity and available space are separate readings.

## Cleanup and privacy

**Add to queue** only stages a file. Use **Review**, inspect each path and drive subtotal, then confirm the move to Trash or Recycle Bin. Recheck failures before retrying. Restore items through the system file manager. The app has no permanent-delete command and never empties the bin.

The estimate counts allocated bytes once per file identity when all hard links are queued. Snapshots, clones, compression, synced folders and drive-specific trash policies can change the result. Space may remain occupied until the bin is emptied. System locations, read-only volumes and network mounts have restrictions. The app checks file identity and metadata before requesting removal. Avoid using it on trees being modified by untrusted processes.

The scan index and queue live in memory. Only the view preference is saved automatically. Empty files, symlinks, unsupported mount types and some platform metadata directories are skipped. Protected paths may require OS permission. Very large trees can use substantial RAM. Scans stay on the device unless you explicitly share a snapshot with a phone. No cloud relay is used.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

The ignored desktop integration test moves a newly generated disposable file into the actual system Trash. Run it explicitly with `cargo test desktop_trash_disposable_file -- --ignored` on a desktop with a working Trash service.

[Desktop builds](https://github.com/GreyManSoftware/KaleiDiskScope/actions) runs the tests and creates platform artifacts. [PLAN.md](PLAN.md) includes the design goals and future verification work.

An optional stress test feeds one million synthetic records through the in-memory index, checks the largest result and applies a hidden-file path filter. Run it with `cargo test --release million_record_index -- --ignored`.
