# Apple listing and previews

The UK English [product page copy](en-GB.json) has one shared subtitle and separate descriptions and search keywords for iOS and macOS. Lead with the task people want to finish. Keep the view names in the interface. Avoid promises about automatic deletion, exact space savings or access to private app storage.

[Apple Ads search terms](apple-ads-en-GB.csv) are a planning sheet for iPhone and iPad. Keep the brand separate from searches about videos, photos and folders. Exclude searches for tools we don't offer. Check actual search terms after launch before expanding beyond exact match. No budget, bids or campaign settings are stored here. Target only storefronts where the app is released.

## Capture before each release

Use Xcode 27.3 with the iOS 27.3 runtime, a native Apple silicon Mac, Rust's aarch64-apple-ios-sim target, Python 3 and FFmpeg with libx264. Run from the repository root.

```sh
python3 packaging/store/capture.py
```

Use `--device iPhone`, `--device iPhoneMedium`, `--device Duo` or `--device iPad` to repeat a single take. Set `FFMPEG` if the executable is outside your PATH. Each run uses fresh simulators and a new folder under dist. The UI test drives the built-in sample library. It selects files, rotates the charts and checks the queue. The script records the actual display, strips screenshot alpha and encodes muted H.264 previews. It leaves existing simulators alone.

| Display | Screenshot pixels | Preview pixels |
| --- | --- | --- |
| iPhone 18 Pro Max | 1320 × 2868 | 886 × 1920 |
| iPhone 18 Pro | 1206 × 2622 | 886 × 1920 |
| iPhone Duo | 2853 × 2007 open, 1398 × 2034 cover | 1920 × 886 |
| iPad Pro 13-inch | 2064 × 2752 | 1200 × 1600 |
| Mac | 2560 × 1600 | 1920 × 1080 |

For Mac, capture the native app separately in sample mode. Use a 16:10 window for screenshots and 16:9 for the video. Start with Prism, switch to Skyline and Orbit, and finish by reviewing the queue. Keep any real file names, pairing codes, notifications and other windows out of view.

Check all three views, names, sizes, the running total and the final frame. On Duo, check the toolbar at the bottom right and the entire open display. Inspect [Apple’s screenshot sizes](https://developer.apple.com/help/app-store-connect/reference/app-information/screenshot-specifications/) and [preview requirements](https://developer.apple.com/help/app-store-connect/reference/app-information/app-preview-specifications/) if the SDK changes. Upload to the matching draft slots in Media Manager and confirm processing before review. This script never publishes anything.

## Verify the draft

On the signing Mac, run `node packaging/store/check.mjs` from the repository root after Apple finishes processing. This read-only check compares both descriptions and keyword fields, checks the storefront holds and manual release, and verifies one preview plus at least four screenshots per mobile display group and three screenshots on Mac. Review the shared subtitle separately under App Information.
