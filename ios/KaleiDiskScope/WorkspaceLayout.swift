import SwiftUI

/// The frame of a fold belongs to the current window. A split-screen window may
/// have no division at all, even on a device with a partially open hinge.
struct WorkspaceLayout {
  var chart: CGRect
  var controls: CGRect

  init(_ proxy: GeometryProxy, landing: Bool = false, searching: Bool = false) {
    var division: CGRect?
    var occlusions: [CGRect] = []
    #if compiler(>=6.4)
      if #available(iOS 27.1, *) {
        division =
          proxy.reservedRegions(kind: .division, options: .includeInactive)
          .first { $0.frame.intersects(CGRect(origin: .zero, size: proxy.size)) }?.frame
        occlusions = proxy.reservedRegions(kind: .occlusion).map(\.frame)
      }
    #endif
    self.init(size: proxy.size, division: division, landing: landing, searching: searching)
    for obstacle in occlusions {
      chart = Self.avoiding(obstacle, in: chart)
      controls = Self.avoiding(obstacle, in: controls)
    }
  }

  init(size: CGSize, division: CGRect?, landing: Bool = false, searching: Bool = false) {
    let w = size.width
    let h = size.height
    let bounds = CGRect(origin: .zero, size: size)
    let fold = division?.intersection(bounds) ?? .null
    let columns = w >= 640 || (w >= 568 && h < 420)
    let vertical = !fold.isNull && fold.height > fold.width
    if vertical && fold.minX >= 245 && w - fold.maxX >= 260 {
      chart = CGRect(x: 0, y: 0, width: fold.minX, height: h)
      controls = CGRect(x: fold.maxX, y: 0, width: w - fold.maxX, height: h)
    } else if !fold.isNull && !vertical && fold.minY >= 180 && h - fold.maxY >= 150 {
      chart = CGRect(x: 0, y: 0, width: w, height: fold.minY)
      controls = CGRect(x: 0, y: fold.maxY, width: w, height: h - fold.maxY)
    } else if columns && h >= 180 {
      let listWidth = min(landing ? 490 : 420, max(284, w * (landing ? 0.50 : 0.44)))
      chart = CGRect(x: 0, y: 0, width: w - listWidth, height: h)
      controls = CGRect(x: chart.maxX, y: 0, width: listWidth, height: h)
    } else {
      let show = h >= 350 && (!searching || h >= 510)
      let top = show ? min(h - 154, h * (landing ? 0.39 : 0.56)) : 0
      chart = CGRect(x: 0, y: 0, width: w, height: top)
      controls = CGRect(x: 0, y: top, width: w, height: h - top)
    }
  }

  // A floating camera cutout can touch either edge of a pane.
  private static func avoiding(_ obstacle: CGRect, in frame: CGRect) -> CGRect {
    let overlap = frame.intersection(obstacle)
    guard !overlap.isNull, overlap.width > 0, overlap.height > 0 else { return frame }
    let options = [
      CGRect(x: frame.minX, y: overlap.maxY, width: frame.width, height: frame.maxY - overlap.maxY),
      CGRect(x: frame.minX, y: frame.minY, width: frame.width, height: overlap.minY - frame.minY),
      CGRect(
        x: overlap.maxX, y: frame.minY, width: frame.maxX - overlap.maxX, height: frame.height),
      CGRect(x: frame.minX, y: frame.minY, width: overlap.minX - frame.minX, height: frame.height),
    ]
    return options.max { $0.width * $0.height < $1.width * $1.height } ?? frame
  }
}

extension View {
  /// Stable view identity keeps the Metal camera, scroll position and input focus
  /// alive as the same two panes move from stacked to side by side.
  func pane(_ frame: CGRect) -> some View {
    self.frame(width: frame.width, height: frame.height)
      .clipped().opacity(frame.isEmpty ? 0 : 1)
      .accessibilityHidden(frame.isEmpty).allowsHitTesting(!frame.isEmpty)
      .position(x: frame.midX, y: frame.midY)
  }
}
