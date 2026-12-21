# KaleiDiskScope for iPhone and iPad

The app targets iOS and iPadOS 17 or later on arm64. SwiftUI hosts a Metal view. The desktop and mobile targets use the same Rust geometry, hit testing, shader, and extension classifier in [kalei-core](../core).

## Build on an Apple silicon Mac

Install Xcode with iOS platform support and stable Rust via rustup. From the repository root, install both targets.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
open ios/KaleiDiskScope.xcodeproj
```

Run the KaleiDiskScope scheme on an arm64 simulator. The Xcode build phase calls Cargo automatically. To run on your device, set your own team in an untracked `ios/Local.xcconfig` and select your iPhone or iPad in Xcode. Use a unique bundle identifier if needed.

```xcconfig
DEVELOPMENT_TEAM = YOUR_TEAM_ID
PRODUCT_BUNDLE_IDENTIFIER = com.example.kaleidiskscope
```

## Explore

- **Explore sample files** works without permissions. Try Prism, Skyline and Orbit. Tap the chart or list to select a file. Drag to rotate, pinch to zoom, and double-tap to reset. Tap the selected file's info button for details and supported previews.
- **Scan Photos** uses the library access you grant. The app measures original resources where available. Builds with the iOS 27 SDK use size metadata on iOS 27. The earlier-system fallback counts local data in chunks without requesting network downloads. This can take time. Unavailable sizes are marked unknown in the list and excluded from charts and totals.
- **Choose folder in Files** scans readable regular files, including hidden folders. Tap **Sources** (the drive icon) to add another folder or Photos. Rescans remove the affected selections. Closing the library clears all selections and releases folder access.
- **Queue** shows the total selected size. Local results are logical sizes. Cloud assets, hard links, shared storage, Trash and Recently Deleted can all change actual space savings. Review deletion carefully as changes may sync to other devices. Files that have changed or cannot be moved to the provider's Trash stay queued. Open Files to review them. There is no permanent-delete fallback.
- Photos and chosen folders work independently of the desktop. The app cannot inspect arbitrary iOS system storage or other apps' private data.

## iPhone Duo

Build with the iOS 27.1 SDK or later for the native Duo layout. In the explorer, the four controls at the bottom of the side toolbar are **Sources**, **View**, **Filters** and **Review queue**, in that order. The queue button is nearest the bottom. iOS moves the toolbar to the opposite edge when the camera is on the left, and to the top when the inner display is in portrait.

- Fold or unfold while exploring. The selection, camera, filters and queue stay with your window. The app reads the fold position from the current window and places the chart and results on opposite sides when space allows.
- Use **Sources → New window** when available to start another library with its own search, view and queue. To put two windows side by side, use [Split View on iPhone Duo](https://support.apple.com/en-ie/guide/iphone/iphrj13y9uxz/ios). Rescan other windows after removing files.
- Tap **View → Reset chart** or double-tap the chart to return to the default camera.

Run the Duo UI tests on an English-language iPhone Duo simulator using Xcode 27.3 or newer. The tests use sample files, manipulate the simulated hinge and capture attachments in the test report.

```sh
xcodebuild -project ios/KaleiDiskScope.xcodeproj -scheme KaleiDiskScope \
  -destination 'platform=iOS Simulator,name=iPhone Duo,OS=latest' \
  -parallel-testing-enabled NO test
```

## Connect to a computer

1. In the desktop explorer, filter to the files you want to show. Open **Phone** and check the list of up to 96 results. Select an address reachable from the phone. Use the loopback option only for a simulator on that computer.
2. On the phone, choose **Connect to computer**. Scan the QR code, or paste the private code. Allow local network access if prompted. Both devices need a direct route, for example over Wi-Fi or a private VPN. This version supports private IPv4 addresses and the shared 100.64.0.0/10 range. No internet relay is provided.
3. Explore the snapshot, queue items and send a suggestion while sharing is active. A loaded snapshot remains visible in memory if the connection drops. Reconnect before the ten-minute deadline to send. The desktop must remain open.
4. Open **Phone** on the computer to discard the suggestion or merge it into the cleanup queue. Review the **entire** queue and confirm on the computer to move anything to Trash.

The desktop opens a temporary listener on the chosen interface. TLS 1.3 uses a new certificate pinned by the private code. Anyone with the code and network access can view names, full paths, drive names, sizes, types, hidden status and queue eligibility. Keep the code private and avoid shared clipboards. File contents are never served. The phone can submit only snapshot indices. Sharing stops on the first accepted suggestion, manual stop, refresh of the scan session, expiry or app exit. Stopping does not erase an already loaded snapshot on a phone.

## Simulator integration checks

Build and install a Debug simulator app with the default bundle ID. Set KDS_SIM to the booted simulator's identifier. Run these from the repository root.

```sh
cargo test --locked simulator_round_trip -- --ignored
xcrun simctl launch --terminate-running-process "$KDS_SIM" com.greymansoftware.kaleidiskscope --check-files
# Once the app has launched, read the test report
cat "$(xcrun simctl get_app_container "$KDS_SIM" com.greymansoftware.kaleidiskscope data)/Documents/sample-check.txt"
```

The first check pairs over loopback with synthetic desktop data and confirms no automatic queue change. The second uses disposable files in the simulator sandbox. It checks hidden ancestry, symlinks, file identity, and queue consistency after either a successful or refused Trash move. Both launch hooks are excluded from device and release builds.
