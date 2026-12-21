#if DEBUG && targetEnvironment(simulator)
  import Foundation

  // Integration fixture scoped to a fresh temporary directory in the simulator sandbox.
  enum SampleCheck {
    private static func checkPanes() throws {
      let examples: [(CGSize, CGRect?)] = [
        (CGSize(width: 310, height: 560), nil),
        (CGSize(width: 390, height: 190), nil),
        (CGSize(width: 380, height: 580), nil),
        (CGSize(width: 870, height: 600), CGRect(x: 450, y: 0, width: 40, height: 600)),
        (CGSize(width: 669, height: 820), CGRect(x: 0, y: 355, width: 669, height: 40)),
      ]
      for (size, fold) in examples {
        let plan = WorkspaceLayout(size: size, division: fold)
        let bounds = CGRect(origin: .zero, size: size)
        guard bounds.contains(plan.controls), plan.controls.width >= 260,
          plan.controls.height >= 145,
          plan.chart.intersection(plan.controls).isEmpty
        else { throw Issue("Overlapping or inaccessible controls") }
        if let fold {
          guard fold.intersection(plan.chart).isEmpty, fold.intersection(plan.controls).isEmpty
          else { throw Issue("Content crosses the fold") }
        }
      }
    }

    @MainActor static func run() async {
      let manager = FileManager.default
      let root = manager.temporaryDirectory.appendingPathComponent(UUID().uuidString)
      let report = manager.urls(for: .documentDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("sample-check.txt")
      let message: String
      do {
        try checkPanes()
        let dir = root.appendingPathComponent(".hidden")
        try manager.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? manager.removeItem(at: root) }
        let url = dir.appendingPathComponent("sample.mov")
        try Data(repeating: 32, count: 1024).write(to: url)
        try manager.createSymbolicLink(
          at: root.appendingPathComponent("link"), withDestinationURL: url)
        let entries = try Library.files(root)
        guard entries.count == 1, let entry = entries.first, entry.kind == 0, entry.hidden,
          entry.size == 1024, entry.eligible,
          case .file(let file, let base, let stamp) = entry.origin
        else { throw Issue("Unexpected scan metadata, count \(entries.count).") }
        let unknown = Entry(
          id: "unknown", name: "cloud.heic", source: "Photos", path: "Photos", size: -1, kind: 5,
          hidden: false, eligible: false, origin: .example)
        let mixed = [unknown, entry]
        guard mixed.measured.count == 1, mixed.measured.first?.id == entry.id,
          mixed.measuredTotal == 1024
        else { throw Issue("Unknown size changed chart or tally") }
        try Data([1, 2]).write(to: url)
        let model = Explorer()
        model.items = entries
        model.toggle(entry)
        await model.submit()
        guard model.queue.contains(entry.id), Stamp(file) != stamp,
          model.message?.contains("changed") == true,
          manager.fileExists(atPath: file.path), base == root.resolvingSymlinksInPath()
        else { throw Issue("Changed file was not protected") }
        model.items = try Library.files(root)
        await model.submit()
        if manager.fileExists(atPath: file.path) {
          guard model.queue.contains(entry.id), model.message?.contains("still queued") == true,
            try Data(contentsOf: file) == Data([1, 2])
          else { throw Issue("Failed removal did not preserve file and queue") }
          message = "PASS · Provider declined Trash, file and queue preserved"
        } else {
          guard model.queue.isEmpty, model.items.isEmpty else {
            throw Issue("Removed item still queued")
          }
          message = "PASS · Moved disposable file to Trash"
        }
      } catch { message = error.localizedDescription }
      try? message.write(to: report, atomically: true, encoding: .utf8)
    }
  }
#endif
