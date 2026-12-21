import AVFoundation
import SwiftUI
import VisionKit

let types = ["Video", "Disk image", "Archive", "Data", "Audio", "Image", "Other"]
private let symbols = [
  "film", "externaldrive", "archivebox", "cylinder", "waveform", "photo", "doc",
]
extension Color {
  init(hex: UInt) {
    self.init(
      red: Double(hex >> 16) / 255, green: Double((hex >> 8) & 255) / 255,
      blue: Double(hex & 255) / 255)
  }
}
private let colors = [0x4bdfcd, 0x9996ff, 0xffac5f, 0x63acff, 0xff86aa, 0xcedf76, 0xabbad0].map {
  Color(hex: UInt($0))
}
private let ink = Color(hex: 0x0b131e)
private let panel = Color(hex: 0x141f2c)
private let mint = Color(hex: 0x91ecd9)
private let modes = ["Prism", "Skyline", "Orbit"]

@main struct KaleiDiskScope: App {
  var body: some Scene {
    WindowGroup(id: "library") { Home().preferredColorScheme(.dark).tint(mint) }
  }
}
extension EnvironmentValues {
  fileprivate var hasVerticalTools: Bool {
    #if compiler(>=6.4)
      if #available(iOS 27.1, *) { return toolbarVerticalEdge != nil }
    #endif
    return false
  }
}

struct Home: View {
  @Environment(\.hasVerticalTools) private var verticalTools
  @StateObject private var model = Explorer()
  @SceneStorage("view") private var mode = UserDefaults.standard.integer(forKey: "view")
  @Environment(\.openWindow) private var openWindow
  @Environment(\.supportsMultipleWindows) private var multipleWindows
  @State private var sources = false
  @State private var afterSheet: (() -> Void)?
  @State private var folder = false
  @State private var pairing = false
  @State private var review = false
  @State private var confirm = false
  @State private var disconnect = false
  @State private var preview: Entry?
  @State private var page = 0
  @FocusState private var searching: Bool
  @State private var resetID = 0
  @Environment(\.scenePhase) var phase
  private var local: Bool { !model.example && model.computer == nil }
  var body: some View {
    ZStack {
      ink.ignoresSafeArea()
      if model.opened { explorer } else { welcome }
      if !model.status.isEmpty {
        Color.black.opacity(0.6).ignoresSafeArea()
        VStack(spacing: 18) {
          ProgressView()
          Text(model.status)
          if let scan = model.scan { Button("Cancel") { scan.cancel() } }
        }.padding(32).background(panel, in: RoundedRectangle(cornerRadius: 22))
      }
      if phase == .background { ink.ignoresSafeArea() }
    }
    .onChange(of: mode) { UserDefaults.standard.set(mode, forKey: "view") }
    .sheet(isPresented: $sources, onDismiss: finishSheet) {
      ScrollView { sourceMenu }.presentationDetents([.medium, .large])
    }
    .sheet(isPresented: $pairing, onDismiss: finishSheet) {
      PairView { code in
        afterSheet = { Task { await model.connect(code) } }
        pairing = false
      }
    }
    .fileImporter(isPresented: $folder, allowedContentTypes: [.folder]) { result in
      do { model.folder(try result.get()) } catch { model.message = error.localizedDescription }
    }
    .sheet(item: $preview) { Preview(entry: $0) }
    .sheet(isPresented: $review, onDismiss: finishSheet) { reviewSheet }
    .alert(
      "KaleiDiskScope",
      isPresented: Binding(get: { model.message != nil }, set: { _ in model.message = nil })
    ) {
      Button("OK") {}
    } message: {
      Text(model.message ?? "")
    }
    .confirmationDialog(
      "Close this library and clear the queue?", isPresented: $disconnect, titleVisibility: .visible
    ) {
      privacyLink
      Button("Close library", role: .destructive) { model.clear() }
    }
    .task {
      #if DEBUG && targetEnvironment(simulator)
        let args = ProcessInfo.processInfo.arguments
        if args.contains("--check-files") {
          await SampleCheck.run()
          return
        }
        if args.contains("--demo") { model.showExample() }
        if let i = args.firstIndex(of: "--mode"), args.indices.contains(i + 1),
          let n = modes.firstIndex(of: args[i + 1])
        {
          mode = n
        }
        if let i = args.firstIndex(of: "--test-pair"), args.indices.contains(i + 1),
          args[i + 1].hasPrefix("KDS1|127.0.0.1|")
        {
          await model.connect(args[i + 1])
          if let first = model.items.first, model.computer != nil {
            model.toggle(first)
            await model.submit()
          }
        }
      #endif
    }
  }
  private func finishSheet() {
    let action = afterSheet
    afterSheet = nil
    action?()
  }
  private func choose(_ action: @escaping () -> Void) {
    if sources {
      afterSheet = action
      sources = false
    } else {
      action()
    }
  }
  private var privacyLink: some View {
    Link("Privacy policy", destination: URL(string: "https://greymansoftware.github.io/KaleiDiskScope/privacy.html")!)
      .font(.subheadline).frame(minHeight: 44)
  }
  private var welcome: some View {
    GeometryReader { geo in
      let layout = WorkspaceLayout(geo, landing: true)
      ZStack(alignment: .topLeading) {
        Chart(entries: Entry.examples, mode: mode, selection: nil) { _ in }
          .allowsHitTesting(false).accessibilityHidden(true).pane(layout.chart)
        ScrollView {
          VStack(spacing: 0) {
            Text("KaleiDiskScope").font(.system(size: 34, weight: .bold)).tracking(-1).lineLimit(1)
              .minimumScaleFactor(0.7)
            Text("Find your largest files").foregroundStyle(.secondary).padding(.top, 4).padding(
              .bottom, 22)
            VStack(spacing: 10) {
              localButtons
              sourceButton("Connect to computer", "desktopcomputer") { pairing = true }
            }
            Button("Explore sample files") { model.showExample() }.padding(.top, 18)
            privacyLink
          }.padding(.horizontal, 20).frame(maxWidth: 540).frame(
            maxWidth: .infinity, minHeight: layout.controls.height)
        }.pane(layout.controls)
      }
    }
  }
  private func sourceButton(_ title: String, _ icon: String, _ action: @escaping () -> Void)
    -> some View
  {
    Button(action: action) {
      HStack(spacing: 16) {
        Image(systemName: icon).frame(width: 28).foregroundStyle(mint).font(.title3)
        Text(title).font(.headline)
        Spacer()
        Image(systemName: "chevron.right").font(.caption).foregroundStyle(.secondary)
      }.padding(18).background(panel, in: RoundedRectangle(cornerRadius: 16))
    }.buttonStyle(.plain)
  }
  @ViewBuilder private var localButtons: some View {
    sourceButton("Scan Photos", "photo.on.rectangle") {
      choose { model.photos() }
    }
    sourceButton("Choose folder in Files", "folder") {
      choose { folder = true }
    }
  }
  private var sourceMenu: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(model.title).font(.title.bold())
      if local {
        Text(
          "Combine folders and Photos in one queue. Rescanning clears selections from that source."
        ).font(.subheadline).foregroundStyle(.secondary)
        localButtons
      }
      if multipleWindows {
        sourceButton("New window", "plus.rectangle.on.rectangle") {
          choose { openWindow(id: "library") }
        }
      }
      privacyLink
      Button("Close library", role: .destructive) {
        choose { if model.queue.isEmpty { model.clear() } else { disconnect = true } }
      }.padding(.top)
    }.padding(22)
  }
  private var explorer: some View {
    let filtered = model.visible
    let start = min(page * 96, max(0, filtered.count - 1) / 96 * 96)
    let current = Array(filtered.dropFirst(start).prefix(96))
    let selected = current.first { $0.id == model.selected } ?? current.first
    return NavigationStack {
      VStack(spacing: 0) {
        GeometryReader { geo in
          let layout = WorkspaceLayout(geo, searching: searching)
          ZStack(alignment: .topLeading) {
            stage(current, selected: selected, compact: layout.chart.width < 350).pane(layout.chart)
            results(
              filtered, start: start, current: current, selected: selected,
              compact: layout.controls.width < 335, showDetails: layout.chart.isEmpty
            ).pane(
              layout.controls)
          }
        }
        if !searching {
          Button {
            review = true
          } label: {
            HStack {
              Image(systemName: "tray.full")
              Text("Queue · \(model.queue.count)").font(.headline)
              Spacer()
              Text(model.queue.isEmpty ? "0 B" : tally).monospacedDigit()
              Image(systemName: "chevron.up").font(.caption)
            }.padding(.horizontal, 20).padding(.vertical, 14).background(Color(hex: 0x1d3539))
          }.disabled(model.queue.isEmpty).accessibilityIdentifier("tally")
        }
      }
      .background(ink.ignoresSafeArea())
      .navigationTitle(model.title)
      .navigationBarTitleDisplayMode(.inline)
      .toolbar { explorerTools }
    }.onChange(of: model.search) { page = 0 }.onChange(of: model.hidden) { page = 0 }.onChange(
      of: model.kind
    ) { page = 0 }
  }

  @ToolbarContentBuilder private var explorerTools: some ToolbarContent {
    // Flexible space precedes the group so the queue stays at the thumb end of the rail.
    if #available(iOS 26.0, *), verticalTools { ToolbarSpacer(.flexible, placement: .bottomBar) }
    ToolbarItem(placement: verticalTools ? .bottomBar : .topBarLeading) {
      Button("Sources", systemImage: "externaldrive") { sources = true }
    }
    ToolbarItemGroup(placement: verticalTools ? .bottomBar : .topBarTrailing) {
      Menu("View", systemImage: "square.3.layers.3d") {
        Picker("View", selection: $mode) {
          ForEach(modes.indices, id: \.self) { i in Text(modes[i]).tag(i) }
        }
        Button("Reset chart", systemImage: "arrow.counterclockwise") { resetID += 1 }
      }
      Menu(
        "Filters",
        systemImage: model.hidden || model.kind != nil
          ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease.circle"
      ) {
        Toggle("Hidden only", isOn: $model.hidden)
        Picker("File type", selection: $model.kind) {
          Text("All types").tag(nil as Int?)
          ForEach(types.indices, id: \.self) { i in Text(types[i]).tag(Optional(i)) }
        }
        Button("Reset filters") { model.resetFilters() }
      }
    }
    ToolbarItem(placement: verticalTools ? .bottomBar : .topBarTrailing) { queueControl }
  }
  private var queueControl: some View {
    Button("Review queue", systemImage: model.queue.isEmpty ? "tray" : "tray.full.fill") {
      searching = false
      review = true
    }.accessibilityValue(model.queue.count == 1 ? "1 file" : "\(model.queue.count) files")
      .accessibilityIdentifier("review")
  }
  private var tally: String {
    let selected = model.queued
    guard !selected.measured.isEmpty, let bytes = selected.measuredTotal else { return "Unknown" }
    return ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
  }
  private func stage(_ rows: [Entry], selected: Entry?, compact: Bool) -> some View {
    VStack(spacing: 0) {
      Picker("View", selection: $mode) {
        ForEach(modes.indices, id: \.self) { i in Text(modes[i]).tag(i) }
      }.pickerStyle(.segmented).padding(.horizontal, 18)
      let measured = rows.measured
      if measured.isEmpty {
        Text(rows.isEmpty ? "No files to display" : "No measured sizes on this page")
          .foregroundStyle(.secondary).frame(maxWidth: .infinity, maxHeight: .infinity)
      } else {
        Chart(entries: measured, mode: mode, selection: selected?.id, resetID: resetID) {
          model.selected = $0.id
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityLabel(
          "Disk usage in \(modes[mode]). Drag to rotate, pinch to zoom, double tap to reset.")
      }
      if let selected {
        HStack {
          Button {
            preview = selected
          } label: {
            HStack(spacing: 10) {
              Image(systemName: symbols[selected.kind]).foregroundStyle(colors[selected.kind])
              VStack(alignment: .leading, spacing: 2) {
                Text(selected.name).font(.headline).foregroundStyle(.white).lineLimit(1)
                  .truncationMode(.middle)
                Text(compact ? selected.formatted : selected.path).font(.caption).foregroundStyle(
                  Color(hex: 0xabbacf)
                ).lineLimit(1)
                  .truncationMode(.middle)
              }
              Spacer()
              if !compact {
                Text(selected.formatted).font(.subheadline.monospacedDigit()).lineLimit(1)
                  .fixedSize()
              }
              Image(systemName: "info.circle")
            }
          }
          .accessibilityIdentifier("details")
          selectButton(selected).accessibilityIdentifier("selection-queue")
        }.padding(.horizontal, 16).padding(.vertical, 8).background(panel)
      }
    }
  }
  private func results(
    _ filtered: [Entry], start: Int, current: [Entry], selected: Entry?, compact: Bool,
    showDetails: Bool
  )
    -> some View
  {
    VStack(spacing: 0) {
      HStack {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField("Find files", text: $model.search).accessibilityIdentifier("find-files").focused(
          $searching
        ).submitLabel(.done).onSubmit { searching = false }.autocorrectionDisabled()
          .textInputAutocapitalization(.never)
        if !model.search.isEmpty {
          Button {
            model.search = ""
          } label: {
            Image(systemName: "xmark.circle.fill")
          }
        }
        if filtered.count > 96 {
          Button {
            page = max(0, start / 96 - 1)
          } label: {
            Image(systemName: "chevron.left")
          }.disabled(start == 0)
        }
        Text(
          filtered.count > 96
            ? "\(start+1)–\(start+current.count) / \(filtered.count)" : "\(filtered.count) files"
        ).font(.caption.monospacedDigit()).foregroundStyle(.secondary)
        if filtered.count > 96 {
          Button {
            page = start / 96 + 1
          } label: {
            Image(systemName: "chevron.right")
          }.disabled(start + 96 >= filtered.count)
        }
      }.padding(.horizontal, 18).padding(.vertical, 12)
      Divider()
      if current.isEmpty {
        ContentUnavailableView("No matching files", systemImage: "folder")
      } else {
        ScrollView {
          LazyVStack(spacing: 0) {
            ForEach(current) { entry in
              row(entry, compact: compact, showDetails: showDetails).padding(.vertical, 10).padding(
                .horizontal, 16
              )
              .background(entry.id == selected?.id ? mint.opacity(0.07) : Color.clear)
              Divider().padding(.leading, 54)
            }
          }
        }.scrollDismissesKeyboard(.immediately).id(start)
      }
    }
  }
  private func row(_ e: Entry, compact: Bool = false, showDetails: Bool = false) -> some View {
    HStack(spacing: 10) {
      Button {
        searching = false
        model.selected = e.id
        if showDetails { preview = e }
      } label: {
        HStack(spacing: 12) {
          Image(systemName: symbols[e.kind]).foregroundStyle(colors[e.kind]).frame(width: 24).font(
            .title3)
          VStack(alignment: .leading, spacing: 3) {
            Text(e.name).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
            Text(
              "\(compact ? e.formatted : e.source) · \(types[e.kind])\(e.hidden ? " · Hidden":"")"
            ).font(.caption)
              .foregroundStyle(.secondary).lineLimit(1)
          }
          Spacer(minLength: 0)
          if !compact {
            Text(e.formatted).font(.subheadline.monospacedDigit()).lineLimit(1).minimumScaleFactor(
              0.7)
          }

        }.contentShape(Rectangle())
      }.buttonStyle(.plain).accessibilityIdentifier("result")
      selectButton(e)
    }
  }
  private func selectButton(_ e: Entry) -> some View {
    Button {
      model.toggle(e)
    } label: {
      Image(
        systemName: !e.eligible
          ? "lock" : model.queue.contains(e.id) ? "checkmark.circle.fill" : "plus.circle"
      )
      .font(.title2).frame(width: 44, height: 44)
    }.buttonStyle(.borderless).disabled(!e.eligible).accessibilityLabel(
      model.queue.contains(e.id) ? "Remove from queue" : "Add to queue")
  }
  private var reviewSheet: some View {
    NavigationStack {
      List {
        if model.queue.isEmpty {
          ContentUnavailableView(
            "Queue is empty", systemImage: "tray",
            description: Text("Use the plus button beside a file to add it here."))
        } else {
          Section {
            ForEach(model.queued) { e in
              VStack(alignment: .leading) {
                row(e)
                Text(e.path).font(.caption).foregroundStyle(.secondary)
              }
            }
          } header: {
            Text("Selected size · \(tally)")
          } footer: {
            Text(
              model.computer != nil
                ? "The computer must approve suggestions. You cannot delete remotely."
                : "An estimate only. Unknown sizes are excluded. Cloud storage, shared data and Recently Deleted can affect space reclaimed."
            )
          }
          if model.example {
            Text("Sample files cannot be removed.")
          } else {
            Button(
              model.computer == nil ? "Review removal" : "Send suggestion",
              role: model.computer == nil ? .destructive : nil
            ) {
              if model.computer != nil { submit() } else { confirm = true }
            }
          }
        }
      }.navigationTitle("Cleanup queue").navigationBarTitleDisplayMode(.inline).toolbar {
        Button("Done", systemImage: "checkmark") { review = false }
      }
      .confirmationDialog(
        "Remove \(model.queue.count) items?", isPresented: $confirm, titleVisibility: .visible
      ) {
        Button("Remove selected items", role: .destructive) { submit() }
      } message: {
        Text(
          "Photos will be deleted and files moved to Trash where supported. Deletion may sync to iCloud, shared folders and other devices."
        )
      }
    }
  }
  private func submit() {
    afterSheet = { Task { await model.submit() } }
    review = false
  }
}
private struct PairView: View {
  let connect: (String) -> Void
  @State private var camera = false
  @State private var code = ""
  @Environment(\.dismiss) var dismiss
  var body: some View {
    NavigationStack {
      ScrollView {
        VStack(spacing: 20) {
          Text(
            "Open Phone in KaleiDiskScope on your computer. Share your results over Wi-Fi or a private VPN, then scan the code."
          ).foregroundStyle(.secondary)
          if camera {
            Scanner(found: connect).clipShape(RoundedRectangle(cornerRadius: 24)).frame(
              height: 280)
          }
          SecureField("Paste private code", text: $code).textFieldStyle(.roundedBorder)
            .textInputAutocapitalization(.never).autocorrectionDisabled()
          Button("Connect") { connect(code) }.buttonStyle(.borderedProminent).disabled(code.isEmpty)
          Spacer()
        }.padding(20)
      }.navigationTitle("Connect to computer").navigationBarTitleDisplayMode(.inline)
        .toolbar { Button("Cancel", systemImage: "xmark") { dismiss() } }
        .task {
          if DataScannerViewController.isSupported, await AVCaptureDevice.requestAccess(for: .video)
          {
            camera = DataScannerViewController.isAvailable
          }
        }
    }
  }
}
