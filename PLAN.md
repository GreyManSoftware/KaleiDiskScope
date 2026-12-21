# KaleiDiskScope

**Design proposal · Windows, Linux and macOS · Rust**

The first thing a user should learn is which files are taking up space, even if they are buried inside a hidden directory on another drive. They should be able to inspect a result, see it in their file manager and set it aside for cleanup without losing their place.

## Visual direction

The Disk usage panel has three views of the same files. Place a three-way switch in the toolbar, with a small silhouette beside each name. Start in Prism on first launch and remember the last view locally. Keep the largest-files list, inspector and cleanup queue in fixed positions.

| View | How to read it | Strength | Risk to test |
| --- | --- | --- | --- |
| **Prism** · 1 | A faceted disc combines all results. Each sector's angle shows the file's share of the filtered total. Selection lifts a facet. | See which files dominate the total. | Thin slivers are hard to target. Group them by parent and expand on demand. |
| **Skyline** · 2 | Each drive has a strip of land. Towers share one linear scale for allocated bytes. | The tallest files stand out across drives, even when buried many folders deep. | A tall file can hide a neighbor. Test an overhead view and bringing a selected file forward. |
| **Orbit** · 3 | Each circular layer is a mounted volume. Angles show shares within that volume. | See which drive holds a file and how much of its visible data the file represents. | Equal-looking sectors on different volumes can represent very different sizes. Always show bytes. For many drives, page through layers and bring the selected drive into view. |

### Switching views

- Click a name, press 1, 2 or 3 with the explorer focused, or use the arrow keys while the switch has focus. Leave shortcuts inactive while editing text or using a dialog.
- Keep the selected file, current folder, drive scope, filters, scroll position, queue and space estimate. Keep file-type colors consistent. Briefly fade in the new view, with immediate switching under reduced motion.
- Remember each view's camera position during the session. If the selected file would be obscured, bring it into view. With one drive selected, Orbit shows one enlarged layer.
- Keep the last view as a local preference. Switching never starts another scan or performs a file operation.

**Design guidance** — Use plain labels for panels and actions. Use an orthographic camera, sharp silhouettes, diffuse side lighting and restrained texture. Keep labels level, sizes exact and color consistent while navigating. Give motion a specific purpose, such as showing where a selected file came from. Provide reduced motion, keyboard selection and a list-only view. Avoid idle rotation.

### A distinctive interaction to test

Selecting a file in any view or the list reveals a path back through its parent folders. Each step shows the folder's total size and the siblings responsible for most of it. Clicking a parent moves the focus there while keeping the original file marked. A user who finds one large render can immediately see whether it is an isolated export or one of hundreds of cached renders.

Try this comparison with the same dataset in each design. Find the largest hidden file, identify its parent, add it and a file on another drive to the queue, then determine which drive benefits most. Measure time, wrong selections and whether the user can explain the estimate. Compare against the ranked list alone.

## First release

1. **Account for every mount.** Inventory every accessible mount in the current user session. Show capacity, free space, mount points, filesystem, read-only state and scan status where reported. Group aliases while retaining their paths. Show inaccessible mounts and incomplete scans explicitly. Keep virtual and system mounts in an expandable group. Offer network scans separately so a slow share cannot stall local results. Refresh on attach and detach.
2. **Find large files immediately.** Start read-only scans of local data volumes, including removable drives. Stream the largest results as they become available. Include hidden files, hidden ancestors and deeply nested ordinary folders by default. Allow separate filters for hidden status, size, drive, type, path and modified date. Explain why a file matched, including the hidden parent where relevant. Show permission gaps and allow pause, cancel and rescan per volume.
3. **Inspect before acting.** Present full path, volume, type, modified time, logical length and allocated size where available. Infer type from extension and platform metadata first. Offer a bounded signature check for an ambiguous local file on request. Avoid downloading cloud placeholders or executing files. Flag unknowns and disagreements. Provide Reveal, Copy path and Add to queue from both the map and list.
4. **Review across drives.** Keep one Cleanup queue through searches, filters and navigation. Support range selection, remove, clear and per-drive subtotals. Before confirmation, show full paths, warnings, estimated reclaimable space and any unavailable items. Offer Move to Trash or Recycle Bin. Report each outcome and retain failed items with reasons. Leave emptying the bin to the user.

### Space accounting and deletion

- Rank by allocated bytes when known. Label logical-size fallbacks. Keep volume free-space readings distinct from the sum of scanned files. Explain gaps from protected paths, snapshots and filesystem overhead. Avoid summing shared capacity across volumes.
- Deduplicate mount aliases and identical directory entries. Track distinct hard links by volume and file identity. When any known link remains outside the queue, attribute zero reclaimable bytes to that file. Count its allocation once when the last link is included. Keep uncertain amounts separate if identity or link counts cannot be trusted.
- Label the running figure **estimated after emptying Trash**. Sparse files, compression, snapshots and shared blocks can make file length a poor estimate. Flag shared storage uncertainty and report unknown sizes separately. [Apple's discussion of APFS free space](https://developer.apple.com/forums/thread/736115) illustrates the issue.
- Recheck the mounted volume, file identity, type, size and modification time immediately before each action. Skip unavailable or changed entries, including replaced links, and request fresh review. Avoid automatic privilege escalation. Protect OS-managed paths and treat application bundles as units for inspection. Start with individual regular files only.
- If recoverable removal cannot be assured, disable that action for the item and explain why. Never silently switch to permanent deletion. Do not provide a bulk empty-bin action in the first release.

## Rust implementation

Use [Iced's custom shader widget](https://docs.rs/iced/latest/iced/widget/shader/) for the scene within a desktop shell. [wgpu](https://wgpu.rs/) provides the graphics layer for Metal, DirectX 12 and Vulkan. Validate text quality, accessibility and graphics fallback on each OS before committing to the shell. Keep scanning and cleanup independent of rendering.

Use one Rust explorer model and a `ViewMode` enum with `Prism`, `Skyline` and `Orbit`. Each layout reads the same filtered snapshot and maps selectable shapes to stable file or group IDs. Share sector geometry between Prism and Orbit. Use instanced columns for Skyline. Render only the active view. Cache bounded layout data by scan revision, filter and view, and discard stale layout work during rapid switching. The additional work is primarily layout, pointer selection, occlusion handling and testing across graphics backends.

| Platform | Inventory | Reveal and recoverable removal |
| --- | --- | --- |
| Windows | Enumerate volumes with their [drive letters and mounted folders](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumepathnamesforvolumenamew). Include mapped network drives separately. | [Explorer selection](https://learn.microsoft.com/windows/win32/api/shlobj_core/nf-shlobj_core-shopenfolderandselectitems) and [Shell recycling](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags) with permanent deletion vetoed. |
| macOS | Use [FileManager volume enumeration](https://developer.apple.com/documentation/Foundation/FileManager). Reconcile APFS volumes with shared storage. | [NSWorkspace](https://developer.apple.com/documentation/appkit/nsworkspace/activatefileviewerselecting%28_%3A%29) for Finder selection and recycling. |
| Linux | Read [mountinfo](https://man.archlinux.org/man/proc_pid_mountinfo.5.en) in the current namespace and account for bind mounts. | Use [FileManager1.ShowItems](https://wiki.freedesktop.org/www/Specifications/file-manager-interface/) or open the parent directory when unsupported. Use [GIO Trash](https://docs.gtk.org/gio/method.File.trash.html) where supported. |

Use bounded worker pools with per-device concurrency limits, batched scan updates and a local, disposable metadata index. Keep OS-native paths lossless. Avoid following symlinks, junctions or crossing mount boundaries during ordinary traversal. Enumerate each independent root separately. Keep the top results and visible aggregates in memory. Group small entries for display, retaining individual results for searching. Freeze the selected object while results stream in. Keep paths and scan data on the device.

## Build sequence and acceptance checks

| Stage | Ready to advance when |
| --- | --- |
| 1. Native visual prototype | Build Prism and the shared switch first, then Orbit and Skyline. Verify all three on synthetic data on all three systems. Keyboard and pointer selection agree with the ranked list. Test high DPI, reduced motion and integrated graphics. |
| 2. Read-only inventory and index | A fixture with a million entries yields progressive, cancellable results. Hidden ancestors, mount aliases, permissions, link cycles, sparse files and unplugged drives have automated checks. |
| 3. Exploration | Switch through all three views mid-scan with hidden files filtered and items queued on two drives. Verify selection, tally, filters, list position and scan continuity. Relaunch and check the saved view. Reveal selects the intended file or reports a parent-folder fallback. Test long, Unicode and platform-specific paths. |
| 4. Cleanup | Test on disposable volumes only. Verify cross-drive estimates, last-link handling, changed identities, remounts, failed moves and recovery from the system bin. Unsupported recycling must leave the original untouched. |
| 5. Distribution | Test install, launch, scan, reveal and cleanup on clean Windows, macOS and Linux systems. Prepare a signed Windows installer, signed and notarized macOS app and tested Linux packages. |

Defer duplicate-content hashing, automatic cleanup rules, permanent deletion and historical scans until the core workflow has earned users' trust.

## Future remote access

The current companion connects directly over Wi-Fi or a private VPN. For a future opt-in relay, have both devices initiate outbound connections and preserve end-to-end encryption between them. Continue verifying the desktop using the private pairing code. Keep snapshot contents and pairing credentials out of relay logs.

The computer must be online to share results or receive suggestions. Keep the current snapshot scope, expiry, stop-sharing control and desktop confirmation. Test dropped connections, reconnects and expired codes before deployment. Hosting and operating costs remain open decisions.
