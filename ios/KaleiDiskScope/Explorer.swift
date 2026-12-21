import SwiftUI

@MainActor final class Explorer: ObservableObject {
  @Published var items: [Entry] = []
  @Published var queue = Set<String>()
  @Published var selected: String?
  @Published var search = ""
  @Published var hidden = false
  @Published var kind: Int?
  @Published var status = ""
  @Published var message: String?
  @Published var example = false
  @Published var computer: Invitation?
  @Published var scan: Task<Void, Never>?
  @Published var opened = false
  private var grants = [URL]()
  deinit { for url in grants { url.stopAccessingSecurityScopedResource() } }
  var title: String { example ? "Sample library" : computer != nil ? "Computer" : "My library" }
  var visible: [Entry] {
    if !hidden && kind == nil && search.isEmpty { return items }
    return items.filter {
      (!hidden || $0.hidden) && (kind == nil || $0.kind == kind)
        && (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search)
          || $0.path.localizedCaseInsensitiveContains(search))
    }
  }
  var queued: [Entry] { queue.isEmpty ? [] : items.filter { queue.contains($0.id) } }
  func toggle(_ entry: Entry) {
    guard entry.eligible else { return }
    if queue.contains(entry.id) { queue.remove(entry.id) } else { queue.insert(entry.id) }
    UIImpactFeedbackGenerator(style: .light).impactOccurred()
  }
  func resetFilters() {
    search = ""
    hidden = false
    kind = nil
    selected = nil
  }
  func clear() {
    for url in grants { url.stopAccessingSecurityScopedResource() }
    grants = []
    items = []
    queue = []
    computer = nil
    example = false
    opened = false
    resetFilters()
  }
  func showExample() {
    clear()
    example = true
    items = Entry.examples
    opened = true
  }
  private func merge(_ incoming: [Entry], photos: Bool = false, root: URL? = nil) async {
    let base = root?.resolvingSymlinksInPath().pathComponents
    var keep = items.filter { entry in
      switch entry.origin {
      case .photo: return !photos
      case .file(let url, _, _):
        if let base {
          return !url.pathComponents.starts(with: base)
        }
      default: break
      }
      return true
    }
    let ids = Set(incoming.map(\.id))
    keep.removeAll { ids.contains($0.id) }
    queue.formIntersection(keep.map(\.id))
    let all = keep + incoming
    items = await Task.detached { all.sorted { $0.size > $1.size } }.value
    opened = true
    resetFilters()
  }
  func folder(_ root: URL) {
    guard status.isEmpty else { return }
    guard root.startAccessingSecurityScopedResource() else {
      message = "Access denied. Choose another folder."
      return
    }
    status = "Reading \(root.lastPathComponent)…"
    Task {
      defer { status = "" }
      do {
        let files = try await Task.detached { try Library.files(root) }.value
        if grants.contains(root) {
          root.stopAccessingSecurityScopedResource()
        } else {
          grants.append(root)
        }
        await merge(files, root: root)
      } catch {
        root.stopAccessingSecurityScopedResource()
        message = error.localizedDescription
      }
    }
  }
  func photos() {
    guard status.isEmpty else { return }
    status = "Reading Photos…"
    scan = Task {
      defer {
        status = ""
        scan = nil
      }
      do {
        let data = try await Library.photos { [self] i, n in
          Task { @MainActor in if self.scan != nil { self.status = "Photos · \(i+1) of \(n)" } }
        }
        try Task.checkCancellation()
        await merge(data, photos: true)
      } catch is CancellationError {} catch { message = error.localizedDescription }
    }
  }
  func connect(_ code: String) async {
    guard status.isEmpty else { return }
    status = "Connecting…"
    defer { status = "" }
    do {
      let invite = try Invitation(code)
      let results = try await invite.browse()
      clear()
      items = results
      computer = invite
      opened = true
    } catch { message = error.localizedDescription }
  }
  func submit() async {
    guard status.isEmpty, !queue.isEmpty, !example else { return }
    let batch = queued
    status = "Processing…"
    defer { status = "" }
    do {
      if let computer {
        try await computer.propose(batch.compactMap(\.remoteID))
        clear()
        message = "Suggestion sent. Open Phone on the computer to review it. No files were deleted."
        return
      }
      let photos = batch.filter {
        if case .photo = $0.origin { return true }
        return false
      }
      if !photos.isEmpty {
        try await Library.removePhotos(photos)
        let ids = Set(photos.map(\.id))
        queue.subtract(ids)
        items.removeAll { ids.contains($0.id) }
      }
      let result = await Task.detached {
        var removed = Set<String>()
        var problem: String?
        for entry in batch {
          guard case .file(let url, let root, let stamp) = entry.origin else { continue }
          do {
            try Library.trash(url, root: root, stamp: stamp)
            removed.insert(entry.id)
          } catch { problem = error.localizedDescription }
        }
        return (removed, problem)
      }.value
      queue.subtract(result.0)
      items.removeAll { result.0.contains($0.id) }
      message =
        result.1.map {
          "Some items are still queued. " + $0 + " Review them in Files or rescan the folder."
        }
        ?? "Removed \(batch.count) items. Space may stay in use until Trash or Recently Deleted is emptied."
    } catch { message = error.localizedDescription }
  }
}
