import Foundation
import Photos

struct Issue: LocalizedError {
  let errorDescription: String?
  init(_ message: String) { errorDescription = message }
}

enum Origin {
  case example
  case remote(Int)
  case photo(String, Date?)
  case file(URL, URL, Stamp)
}
struct Entry: Identifiable {
  let id: String, name: String, source: String, path: String, size: Int64, kind: Int, hidden: Bool,
    eligible: Bool, origin: Origin
  var formatted: String {
    size < 0 ? "Unknown" : ByteCountFormatter.string(fromByteCount: size, countStyle: .file)
  }
  var remoteID: Int? {
    if case .remote(let id) = origin { return id }
    return nil
  }
  static var examples: [Entry] {
    let names = [
      "Coastline.mov", "Studio.dmg", "Session.zip", "IMG_2472.MOV", "Model.bin", "Field notes.wav",
      "Sunset.heic",
    ]
    return (0..<54).map { i in
      let name =
        i < names.count
        ? names[i] : "Capture_\(3024-i)." + ["mov", "zip", "dmg", "wav", "heic", "mp4"][i % 6]
      let size = Int64(8_600_000_000 * exp(-Double(i) / 6))
      let source = ["Photos", "Work SSD", "Downloads"][i % 3]
      return Entry(
        id: String(i), name: name, source: source, path: source + "/" + name, size: size,
        kind: Int(kds_type(name)), hidden: i % 7 == 4, eligible: true, origin: .example)
    }
  }
}

extension Array where Element == Entry {
  // Unknown sizes and empty files have no meaningful area in a proportional chart.
  var measured: [Entry] { filter { $0.size > 0 } }
  var measuredTotal: Int64? {
    var sum: Int64 = 0
    for entry in self where entry.size > 0 {
      let result = sum.addingReportingOverflow(entry.size)
      guard !result.overflow else { return nil }
      sum = result.partialValue
    }
    return sum
  }
}

struct Stamp: Equatable {
  let device: UInt64, number: UInt64, modified: Date, size: Int64
  init?(_ url: URL) {
    guard let a = try? FileManager.default.attributesOfItem(atPath: url.path),
      a[.type] as? FileAttributeType == .typeRegular,
      let dev = a[.systemNumber] as? NSNumber, let ino = a[.systemFileNumber] as? NSNumber,
      ino.uint64Value != 0,
      let date = a[.modificationDate] as? Date, let bytes = a[.size] as? NSNumber
    else { return nil }
    device = dev.uint64Value
    number = ino.uint64Value
    modified = date
    size = bytes.int64Value
  }
}
enum Library {
  static func files(_ root: URL) throws -> [Entry] {
    var items: [Entry] = []
    let manager = FileManager.default
    let keys: [URLResourceKey] = [
      .isSymbolicLinkKey, .isDirectoryKey, .isHiddenKey, .isRegularFileKey, .isWritableKey,
    ]
    var failed = false
    var error: NSError?
    NSFileCoordinator().coordinate(readingItemAt: root, options: .withoutChanges, error: &error) {
      folder in
      let base = folder.resolvingSymlinksInPath()
      guard
        let walker = manager.enumerator(
          at: base, includingPropertiesForKeys: keys, options: [.skipsPackageDescendants],
          errorHandler: { _, _ in
            failed = true
            return true
          })
      else {
        failed = true
        return
      }
      var hiddenParents = Set<String>()
      for case let url as URL in walker {
        if Task.isCancelled { break }
        guard let info = try? url.resourceValues(forKeys: Set(keys)), info.isSymbolicLink != true
        else {
          walker.skipDescendants()
          continue
        }
        let hidden =
          info.isHidden == true || url.lastPathComponent.hasPrefix(".")
          || hiddenParents.contains(url.deletingLastPathComponent().path)
        if info.isDirectory == true {
          if [".trash", ".trashes", "$recycle.bin"].contains(url.lastPathComponent.lowercased()) {
            walker.skipDescendants()
            continue
          }
          if hidden { hiddenParents.insert(url.path) }
          continue
        }
        guard info.isRegularFile == true, let stamp = Stamp(url) else { continue }
        let relative = String(url.path.dropFirst(base.path.count))
        items.append(
          Entry(
            id: url.path, name: url.lastPathComponent, source: root.lastPathComponent,
            path: root.lastPathComponent + relative, size: stamp.size,
            kind: Int(kds_type(url.lastPathComponent)), hidden: hidden,
            eligible: info.isWritable == true, origin: .file(url, base, stamp)))
      }
    }
    if let error { throw error }
    if failed && items.isEmpty { throw Issue("The selected folder could not be read.") }
    return items
  }
  static func trash(_ url: URL, root: URL, stamp: Stamp) throws {
    var coordination: NSError?
    var problem: Error?
    NSFileCoordinator().coordinate(writingItemAt: url, options: .forDeleting, error: &coordination)
    { file in
      let real = file.resolvingSymlinksInPath()
      guard file.path == url.path, real.path == url.path,
        real.pathComponents.starts(with: root.pathComponents), Stamp(file) == stamp
      else {
        problem = Issue("The file changed since scanning. Select the folder again.")
        return
      }
      do { try FileManager.default.trashItem(at: file, resultingItemURL: nil) } catch {
        problem = error
      }
    }
    if let coordination { throw coordination }
    if let problem { throw problem }
  }

  static func photos(progress: @escaping @Sendable (Int, Int) -> Void) async throws -> [Entry] {
    let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
    guard status == .authorized || status == .limited else {
      throw Issue("Allow access to selected photos in Settings to explore your library.")
    }
    let assets = PHAsset.fetchAssets(with: nil)
    var items: [Entry] = []
    for i in 0..<assets.count {
      try Task.checkCancellation()
      if i % 10 == 0 { progress(i, assets.count) }
      let asset = assets.object(at: i)
      guard asset.mediaType == .video || asset.mediaType == .image else { continue }
      let resources = PHAssetResource.assetResources(for: asset).filter {
        [PHAssetResourceType.photo, .video, .pairedVideo, .alternatePhoto].contains($0.type)
      }
      guard let resource = resources.first else { continue }
      var size: Int64 = 0
      for part in resources {
        guard let n = await bytes(part) else {
          size = -1
          break
        }
        size += n
      }
      let id = asset.localIdentifier
      let date = asset.creationDate?.formatted(date: .abbreviated, time: .shortened) ?? "Photos"
      items.append(
        Entry(
          id: id, name: resource.originalFilename, source: "Photos", path: date, size: size,
          kind: asset.mediaType == .video ? 0 : 5, hidden: asset.isHidden,
          eligible: asset.canPerform(.delete), origin: .photo(id, asset.modificationDate)))
    }
    return items
  }
  private static func bytes(_ resource: PHAssetResource) async -> Int64? {
    #if compiler(>=6.4)
      if #available(iOS 27, *) { return resource.dataSize.map { Int64($0) } }
    #endif
    // Older systems have no size metadata. Count local chunks without retaining the media.
    let options = PHAssetResourceRequestOptions()
    options.isNetworkAccessAllowed = false
    return await withCheckedContinuation { continuation in
      let count = ByteCounter()
      PHAssetResourceManager.default().requestData(
        for: resource, options: options, dataReceivedHandler: { count.add($0.count) },
        completionHandler: { error in
          continuation.resume(returning: error == nil ? count.value : nil)
        })
    }
  }
  static func removePhotos(_ entries: [Entry]) async throws {
    var assets: [PHAsset] = []
    for e in entries {
      guard case .photo(let id, let date) = e.origin,
        let asset = PHAsset.fetchAssets(withLocalIdentifiers: [id], options: nil).firstObject,
        asset.modificationDate == date, asset.canPerform(.delete)
      else { throw Issue("Photo access or content changed. Refresh Photos first.") }
      assets.append(asset)
    }
    let selected = assets as NSArray
    try await PHPhotoLibrary.shared().performChanges { PHAssetChangeRequest.deleteAssets(selected) }
  }
}
private final class ByteCounter: @unchecked Sendable {
  private let lock = NSLock()
  private var total: Int64 = 0
  var value: Int64 { lock.withLock { total } }
  func add(_ count: Int) { lock.withLock { total += Int64(count) } }
}
