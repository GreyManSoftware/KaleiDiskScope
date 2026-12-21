// Run only on the dedicated simulators created by the store capture script.
#if STORE_CAPTURE
import XCTest

@MainActor
final class StoreCapture: XCTestCase {
  private func frame(_ name: String, hold: TimeInterval = 1.1) {
    Thread.sleep(forTimeInterval: 0.65)
    let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    shot.name = "store-" + name
    shot.lifetime = .keepAlways
    add(shot)
    Thread.sleep(forTimeInterval: hold)
  }

  func testPreview() throws {
    continueAfterFailure = false
    let device = XCUIDevice.shared
    device.hinge?.angle = .pi
    device.orientation = .portrait
    let app = XCUIApplication()
    app.launchArguments = ["--demo", "--mode", "Skyline"]
    app.launch()
    let selected = app.buttons["details"]
    XCTAssertTrue(selected.waitForExistence(timeout: 12))
    let views = app.segmentedControls.buttons
    let rows = app.buttons.matching(identifier: "result")
    let addFile = app.buttons["selection-queue"]
    func turn(_ dx: CGFloat) {
      let mode = views["Prism"].firstMatch.frame
      let bar = selected.frame
      let start = app.coordinate(withNormalizedOffset: .zero).withOffset(
        CGVector(dx: bar.midX, dy: (mode.maxY + bar.minY) / 2))
      start.press(forDuration: 0.12, thenDragTo: start.withOffset(CGVector(dx: dx, dy: 0)),
                  withVelocity: XCUIGestureVelocity(rawValue: 110), thenHoldForDuration: 0.12)
    }
    frame("Skyline", hold: 2)
    turn(108)
    rows.element(boundBy: 1).tap()
    XCTAssertTrue(selected.label.contains("Studio.dmg"))
    addFile.tap()
    frame("Select")
    views["Prism"].firstMatch.tap()
    frame("Prism")
    turn(-125)
    rows.element(boundBy: 2).tap()
    addFile.tap()
    XCTAssertTrue(app.buttons["tally"].label.contains("Queue · 2"))
    views["Orbit"].firstMatch.tap()
    frame("Orbit")
    turn(98)
    app.buttons["review"].tap()
    XCTAssertTrue(app.staticTexts["Sample files cannot be removed."].waitForExistence(timeout: 5))
    frame("Queue", hold: 2)
    app.buttons["Done"].tap()
    views["Skyline"].firstMatch.tap()
    frame("Finish", hold: 1.6)
    frame("Stop", hold: 1)
    if let hinge = device.hinge {
      hinge.angle = 0
      Thread.sleep(forTimeInterval: 1.6)
      frame("Cover")
    }
  }
}
#endif
