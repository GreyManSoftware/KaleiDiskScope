import Metal
import QuartzCore
import SwiftUI

struct Chart: UIViewRepresentable {
  let entries: [Entry]
  let mode: Int
  let selection: String?
  var resetID = 0
  let pick: (Entry) -> Void
  func makeUIView(context: Context) -> MetalChart { MetalChart() }
  func updateUIView(_ view: MetalChart, context: Context) {
    view.pick = pick
    view.resetID = resetID
    view.show(entries, selected: selection, mode: mode)
  }
}

final class MetalChart: UIView {
  private struct Mark: Encodable {
    let name: String, size: Int64, kind: Int, volume: Int
  }
  private struct Frame: Encodable {
    var mode = 0, angle: CGFloat = 0, zoom: CGFloat = 1, selected = -1, drives: [String] = [],
      items: [Mark] = []
  }
  override class var layerClass: AnyClass { CAMetalLayer.self }
  private var renderer: UnsafeMutableRawPointer?
  private var frameData = Frame()
  private var entries: [Entry] = []
  private var labels: [UILabel] = []
  private var dirty = true
  private var lastSize = CGSize.zero
  private var lastScale: CGFloat = 0
  var pick: ((Entry) -> Void)?
  var resetID = 0 { didSet { if oldValue != resetID { resetView() } } }
  init() {
    super.init(frame: .zero)
    clipsToBounds = true
    registerForTraitChanges([UITraitDisplayScale.self]) {
      (chart: MetalChart, _: UITraitCollection) in
      chart.layer.contentsScale = chart.traitCollection.displayScale
      chart.refresh()
    }
    isMultipleTouchEnabled = true
    renderer = kds_new(Unmanaged.passUnretained(layer).toOpaque())
    let tap = UITapGestureRecognizer(target: self, action: #selector(selectPoint))
    let reset = UITapGestureRecognizer(target: self, action: #selector(resetView))
    reset.numberOfTapsRequired = 2
    tap.require(toFail: reset)
    addGestureRecognizer(tap)
    addGestureRecognizer(reset)
    addGestureRecognizer(UIPinchGestureRecognizer(target: self, action: #selector(pinch)))
    addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(pan)))
  }
  required init?(coder: NSCoder) { fatalError() }
  deinit { if let renderer { kds_drop(renderer) } }
  @objc private func selectPoint(_ g: UITapGestureRecognizer) {
    guard let renderer else { return }
    let p = g.location(in: self)
    let n = Int(kds_hit(renderer, Float(p.x), Float(p.y)))
    if entries.indices.contains(n) {
      UISelectionFeedbackGenerator().selectionChanged()
      pick?(entries[n])
    }
  }
  @objc private func resetView() {
    frameData.angle = 0
    frameData.zoom = 1
    refresh()
  }
  @objc private func pan(_ g: UIPanGestureRecognizer) {
    frameData.angle += g.translation(in: self).x * 0.012
    g.setTranslation(.zero, in: self)
    refresh()
  }
  @objc private func pinch(_ g: UIPinchGestureRecognizer) {
    frameData.zoom = min(3, max(0.55, frameData.zoom * g.scale))
    g.scale = 1
    refresh()
  }
  func show(_ items: [Entry], selected: String?, mode: Int) {
    let index = items.firstIndex { $0.id == selected } ?? -1
    guard
      entries.map(\.id) != items.map(\.id) || entries.map(\.size) != items.map(\.size)
        || index != frameData.selected || mode != frameData.mode
    else { return }
    entries = items
    if mode != frameData.mode { frameData = Frame(mode: mode) }
    frameData.selected = index
    var drives: [String] = []
    frameData.items = entries.map { e in
      if !drives.contains(e.source) { drives.append(e.source) }
      return Mark(
        name: e.name, size: e.size, kind: e.kind, volume: drives.firstIndex(of: e.source)!)
    }
    frameData.drives = drives
    refresh()
  }
  private func refresh() {
    dirty = true
    setNeedsLayout()
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    refresh()
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    let scale = traitCollection.displayScale
    guard window != nil, scale > 0, bounds.width > 1, bounds.height > 1,
      dirty || bounds.size != lastSize || scale != lastScale
    else {
      return
    }
    lastSize = bounds.size
    dirty = false
    labels.forEach { $0.isHidden = true }
    lastScale = scale
    layer.contentsScale = scale
    guard let renderer, let data = try? JSONEncoder().encode(frameData),
      let json = String(data: data, encoding: .utf8),
      let out = kds_draw(
        renderer, json, UInt32(bounds.width * scale), UInt32(bounds.height * scale), Float(scale))
    else {
      label(0, "Chart unavailable · Use the list", bounds.midX, bounds.midY, 13, true)
      return
    }
    defer { kds_free(out) }
    guard
      let list = try? JSONSerialization.jsonObject(with: Data(String(cString: out).utf8))
        as? [[Any]]
    else { return }
    for (i, row) in list.enumerated() {
      guard let xy = row[0] as? [NSNumber], let text = row[1] as? String,
        let size = row[2] as? NSNumber, let plate = row[3] as? Bool
      else { continue }
      label(i, text, xy[0].doubleValue, xy[1].doubleValue, size.doubleValue, plate)
    }
  }
  private func label(
    _ index: Int, _ text: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat, _ plate: Bool
  ) {
    while labels.count <= index {
      let v = UILabel()
      v.textColor = .white
      v.textAlignment = .center
      v.layer.cornerRadius = 6
      v.clipsToBounds = true
      addSubview(v)
      labels.append(v)
    }
    let l = labels[index]
    l.text = text
    l.font = .monospacedDigitSystemFont(ofSize: size, weight: .semibold)
    l.backgroundColor = plate ? UIColor(white: 0.055, alpha: 0.85) : .clear
    l.sizeToFit()
    l.bounds.size.width += 12
    l.bounds.size.height += 4
    l.center = CGPoint(x: max(l.bounds.midX, min(bounds.width - l.bounds.midX, x)), y: y)
    l.isHidden = false
  }
}
