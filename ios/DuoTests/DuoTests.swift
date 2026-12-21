import XCTest

@MainActor
final class DuoTests: XCTestCase {
  private func capture(_ name: String) {
    let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    shot.name = name
    shot.lifetime = .keepAlways
    add(shot)
  }
  private func pose(_ hinge: XCUIHinge, degrees: CGFloat, _ orientation: UIDeviceOrientation) {
    hinge.angle = degrees * .pi / 180
    XCUIDevice.shared.orientation = orientation
    // The compositor can still be rotating after the test manager declares the scene idle.
    Thread.sleep(forTimeInterval: 1.6)
  }
  func testExploreAcrossDisplays() throws {
    continueAfterFailure = false
    let device = XCUIDevice.shared
    guard let hinge = device.hinge else { throw XCTSkip("Requires the iPhone Duo simulator") }
    let original = hinge.angle
    let orientation = device.orientation
    defer {
      hinge.angle = original
      device.orientation = orientation
    }
    let app = XCUIApplication()
    app.launchArguments = ["--demo", "--mode", "Skyline"]
    pose(hinge, degrees: 0, .portrait)
    app.launch()
    let selected = app.buttons["details"]
    let review = app.buttons["review"]
    XCTAssertTrue(selected.waitForExistence(timeout: 8))
    app.buttons.matching(identifier: "result").element(boundBy: 1).tap()
    app.buttons["selection-queue"].tap()
    XCTAssertTrue(selected.label.contains("Studio.dmg"), selected.label)
    let firstValue = app.buttons["tally"].label
    XCTAssertTrue(firstValue.contains("Queue · 1"), firstValue)
    for (name, angle, position, vertical) in [
      ("outer", CGFloat(0), UIDeviceOrientation.portrait, true),
      ("open", 180, .portrait, true), ("book", 90, .portrait, true),
      ("tabletop", 90, .landscapeLeft, false),
      ("portrait", 180, .landscapeLeft, false),
      ("cover", 0, .landscapeLeft, true),
    ] {
      pose(hinge, degrees: angle, position)
      capture(name)
      XCTAssertTrue(selected.label.contains("Studio.dmg"), selected.label)
      XCTAssertEqual(app.buttons["tally"].label, firstValue)
      let buttons = [app.buttons["Sources"], app.buttons["View"], app.buttons["Filters"], review]
      for item in buttons { XCTAssertTrue(item.isHittable, item.description) }
      if vertical {
        XCTAssertGreaterThan(review.frame.midY, app.buttons["tally"].frame.minY - 4)
        XCTAssertLessThan(buttons[0].frame.midY, buttons[1].frame.midY)
        XCTAssertLessThan(buttons[1].frame.midY, buttons[2].frame.midY)
        XCTAssertLessThan(buttons[2].frame.midY, review.frame.midY)
        if name == "cover" {
          XCTAssertLessThan(review.frame.midX, selected.frame.minX)
        } else {
          XCTAssertGreaterThan(review.frame.midX, selected.frame.maxX)
        }
        for item in buttons { XCTAssertEqual(item.frame.midX, review.frame.midX, accuracy: 5) }
      } else {
        for item in buttons { XCTAssertEqual(item.frame.midY, review.frame.midY, accuracy: 5) }
      }
    }
    pose(hinge, degrees: 180, .portrait)
    review.tap()
    XCTAssertTrue(app.staticTexts["Sample files cannot be removed."].waitForExistence(timeout: 4))
    capture("queue")
    app.buttons["Done"].tap()
    app.segmentedControls.buttons["Orbit"].firstMatch.tap()
    capture("orbit")
    app.segmentedControls.buttons["Prism"].firstMatch.tap()
    capture("prism")
    XCTAssertEqual(app.buttons["tally"].label, firstValue)
    app.buttons["View"].tap()
    XCTAssertTrue(app.buttons["Reset chart"].waitForExistence(timeout: 3))
    app.buttons["Reset chart"].tap()
    app.buttons["Filters"].tap()
    capture("filters")
    app.buttons["Hidden only"].tap()
    XCTAssertTrue(app.buttons["details"].label.contains("Model.bin"))
    app.buttons["Sources"].tap()
    capture("sources")
    XCTAssertTrue(app.buttons["Close library"].waitForExistence(timeout: 5))
    app.buttons["New window"].tap()
    Thread.sleep(forTimeInterval: 2)
    let totals = app.buttons.matching(identifier: "tally").allElementsBoundByIndex.map { $0.label }
    XCTAssertEqual(totals.count, 2)
    XCTAssertTrue(totals.contains(firstValue))
    XCTAssertTrue(totals.contains { $0.contains("Queue · 0") })
  }

}
