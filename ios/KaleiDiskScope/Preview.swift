import AVKit
import Photos
import QuickLook
import SwiftUI

struct Preview: View {
  let entry: Entry
  @State private var url: URL?
  @State private var image: UIImage?
  @State private var player: AVPlayer?
  @State private var unavailable = false
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    NavigationStack {
      ScrollView {
        VStack(alignment: .leading, spacing: 16) {
          Text(entry.name).font(.title2.bold()).textSelection(.enabled)
          Text(entry.path).foregroundStyle(.secondary).textSelection(.enabled)
          Text("\(types[entry.kind])  ·  \(entry.formatted)\(entry.hidden ? "  ·  Hidden":"")")
          if case .file(let file, _, _) = entry.origin {
            Button("Quick Look", systemImage: "eye") { url = file }.buttonStyle(.bordered)
            ShareLink(item: file)
          }
          if case .photo = entry.origin {
            if let player {
              VideoPlayer(player: player).aspectRatio(16 / 9, contentMode: .fit)
            } else if let image {
              Image(uiImage: image).resizable().scaledToFit()
            } else if unavailable {
              Text("Preview unavailable on this device.")
            } else {
              ProgressView()
            }
          }
          if entry.remoteID != nil {
            Text("Only metadata is shared. Open the file on the computer.").foregroundStyle(
              .secondary)
          }
          Spacer()
        }.frame(maxWidth: .infinity, alignment: .leading).padding(24)
      }
      .quickLookPreview($url)
      .toolbar { Button("Done", systemImage: "checkmark") { dismiss() } }
      .task {
        guard case .photo(let id, _) = entry.origin else { return }
        guard
          let asset = PHAsset.fetchAssets(withLocalIdentifiers: [id], options: nil).firstObject
        else {
          unavailable = true
          return
        }
        if asset.mediaType == .video {
          PHImageManager.default().requestPlayerItem(forVideo: asset, options: nil) { item, _ in
            DispatchQueue.main.async {
              player = item.map { AVPlayer(playerItem: $0) }
              unavailable = item == nil
            }
          }
        } else {
          PHImageManager.default().requestImage(
            for: asset, targetSize: CGSize(width: 1600, height: 1600), contentMode: .aspectFit,
            options: nil
          ) { img, _ in
            DispatchQueue.main.async {
              image = img
              unavailable = img == nil
            }
          }
        }
      }
      .onDisappear { player?.pause() }
    }
  }
}
