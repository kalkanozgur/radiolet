import XCTest

/// Walks through the app on a simulator as android/phone.sh does on an emulator. The search asks the real station
/// directory and the player real stations; steps that need one that does not answer are left out, and said so.
final class TourTests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() { continueAfterFailure = true }

    // MARK: The parts of the tour, in the order of their names

    func test1GuideThenRadio() {
        launch()
        // The first start tells how the app is used, once.
        see("How to use it")
        picture("01-guide")
        tap("OK")
        see("Radio Paradise Rock")
        gone("I like it, add")
        picture("02-main")

        tap("SomaFM Left Coast 70s")
        XCTAssertTrue(sound(), "no sound")
        guard has(app.buttons["Add to favorites"].firstMatch, enabled: 60) else { return left("no song came: heart, history") }
        sleep(4)    // the cover comes a moment later
        picture("03-playing")
        tap("Add to favorites")
        see("Remove from favorites")

        tap("Sleep timer")
        tap("15 min")
        XCTAssertTrue(now(says: "sleep "), "no time to sleep at")
        picture("04-sleep")
        tap("Sleep timer")
        tap("Off")
        XCTAssertFalse(now(says: "sleep ", 1), "still going to sleep")

        // In a pocket: without sound iOS would suspend the app within seconds.
        XCUIDevice.shared.press(.home)
        XCTAssertTrue(app.wait(for: .runningBackground, timeout: 20), "did not leave the screen")
        RunLoop.current.run(until: Date().addingTimeInterval(20))    // sleep() would also hold up the news about the app
        XCTAssertEqual(app.state, .runningBackground, "suspended in the background")
        app.activate()
        XCTAssertTrue(now(says: "Playing"), "silent after the background")

        tap("Next station")
        XCTAssertTrue(now(says: "SomaFM Underground 80s"), "next")
        tap("Previous station")
        XCTAssertTrue(now(says: "SomaFM Left Coast 70s"), "previous")
        tap("Stop")
        XCTAssertTrue(now(says: "Stopped"), "stop")

        tap("History")
        see("Clear history")
        picture("05-history")
        tap("Favorites")
        see("Copy to Spotify")
        picture("06-favorites")
        // A song opens on the chosen service, here in the browser.
        app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "SomaFM Left Coast 70s")).firstMatch.tap()
        let browser = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        XCTAssertTrue(browser.wait(for: .runningForeground, timeout: 40), "the song did not open")
    }

    func test2SharedLinks() {
        launch()
        see("Radio Paradise Rock")
        // Asks first; what is in the list is played, the rest is searched for.
        open("radiolet:#station=Radyo+Eksen")
        picture("07-link")
        see("Shared station · Radyo Eksen")
        picture("07-shared")
        tap("Close")
        // Another link takes the place of a question that is still there.
        open("radiolet:#station=ROCK+FM")
        see("Shared station · ROCK FM")
        open("radiolet:#song=Air+-+Kelly")
        see("Open on Spotify")
        tap("Close")
        open("radiolet:#url=x")
        see("Invalid share link.")
        open("radiolet:#station=Radio+Bergamo")
        app.alerts.buttons["Find stations"].firstMatch.tap()
        see("Radio Bergamo")
        back()

        tap("Radio Paradise Rock: options")
        picture("08-options")
        tap("Share")
        XCTAssertTrue(app.otherElements["ActivityListView"].waitForExistence(timeout: 60), "nothing to share with")
        sleep(2)
        picture("09-share")
    }

    func test3SearchAndDiscovery() {
        launch()
        tap("Find stations")
        see("Add by stream address")
        see("Turn on")    // suggestions wait for a yes
        picture("10-search")
        type("bergam")
        guard find("Radio Bergamo", 25) != nil else { return left("the directory did not answer: search, discovery") }
        see("Stations: ")
        picture("11-found")
        // A tap listens and changes nothing else.
        app.buttons.matching(starts("Radio Bergamo")).firstMatch.tap()
        see("Playing · ")
        back()
        see("I like it, add")
        picture("12-unlisted")
        tap("I like it, add")
        gone("I like it, add")

        // The styles picked by hand choose the suggestions without a record of the listening.
        tap("Find stations")
        tap("Choose the styles you love")
        tap("Blues")
        tap("Classical")
        picture("13-styles")
        back()
        see("Styles you love: Blues, Classical")
        if find("From the styles you love", 25) == nil {
            // The directory may not answer once; opening the page again asks again.
            picture("14-no-answer")
            back()
            tap("Find stations")
        }
        see("From the styles you love", 25)
        see("Match: blues")
        gone("Turn on")
        picture("14-loved")
        tap("Styles you love: Blues, Classical")
        tap("Blues")
        tap("Classical")
        back()
        tap("Turn on")
        // The favorite of the first part counts as listening; without it the list says what is liked.
        if find("For you: ", 25) == nil { see("From your stations: ") }
        picture("15-suggested")
        // Enter looks for the genre itself, not only for names.
        type("jazz\n")
        see("Stations: ", 25)
        see(" · jazz")
        picture("16-genre")
        back()

        // Discovery plays something that is not in the list, and so does Next once the setting says so.
        tap("Discover a station")
        see("Not for me, next", 25)
        picture("17-discovered")
        tap("Not for me, next")
        see("will not be suggested again")
        see("Not for me, next", 25)    // of the station that came instead
        tap("Settings")
        flip("Smart Next")
        picture("18-discovery-settings")
        tap("Not suggested")
        tap("Delete")
        back()
        gone("Not suggested")
        back()
        tap("Next recommendation")
        see("I like it, add", 25)
    }

    func test4SettingsAndAbout() {
        launch()
        tap("Settings")
        see("Search songs on")
        picture("19-settings")
        tap("About")
        see("radio-browser.info")
        see("Report a fault or suggest something")
        see("Version ")
        picture("22-about")
    }

    /// The list goes to a file and comes back from it, through the pages of Files.
    func test5ListFile() {
        launch()
        tap("Settings")
        tap("Save the list to a file")
        XCTAssertTrue(app.otherElements["ActivityListView"].waitForExistence(timeout: 60), "the list goes nowhere")
        see("stations")
        sleep(2)
        picture("20-export")
        find("Save to Files", 10)?.tap()
        let save = app.buttons["Save"].firstMatch
        guard save.waitForExistence(timeout: 60) else { return left("Files did not open: the list file") }
        picture("20-save")
        save.tap()
        sleep(5)
        tap("Open a list file")
        // Files lists a new file among the recent ones after a while, in its folder at once.
        let file = app.cells["stations, txt"].firstMatch
        if !file.waitForExistence(timeout: 30) {
            for (name, shot) in [("Browse", "21-browse"), ("On My iPhone", "21-folder")] where !file.exists {
                let there = app.descendants(matching: .any).matching(starts(name)).firstMatch
                if there.waitForExistence(timeout: 10) { there.tap() }
                picture(shot)
            }
        }
        guard file.waitForExistence(timeout: 60) else { return left("Files does not show the saved file: opening a list") }
        picture("21-import")
        file.tap()
        see("Stations in the file: ")
        picture("21-import-asked")
        tap("Add to the end")
        see("The list has changed.")
    }

    /// The system's language and its largest text: what matters is still there.
    func test6TurkishAndLargeText() {
        launch("tr")
        see("Radio Paradise Rock")
        XCTAssertTrue(app.buttons["Çal"].exists, "Çal")
        picture("23-turkish")
        tap("İstasyon ara")
        see("Sevdiğin tarzlar")
        picture("24-turkish-search")
        app.terminate()

        launch("tr", size: "UICTContentSizeCategoryAccessibilityXXXL")
        see("Çal")
        picture("25-large-main")
        tap("Ayarlar")
        see("Açılınca çal")
        picture("26-large-settings")
    }

    // MARK: Hands and eyes

    private func launch(_ language: String = "en", size: String = "UICTContentSizeCategoryL") {
        app.launchArguments = [
            "-AppleLanguages", "(\(language))", "-AppleLocale", language == "tr" ? "tr_TR" : "en_US",
            "-UIPreferredContentSizeCategoryName", size,
        ]
        app.launch()
    }

    private func has(_ thing: XCUIElement, enabled seconds: Double) -> Bool {
        wait(NSPredicate(format: "exists == true AND enabled == true"), thing, seconds)
    }

    private func wait(_ wanted: NSPredicate, _ thing: Any, _ seconds: Double) -> Bool {
        XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: wanted, object: thing)], timeout: seconds) == .completed
    }

    private func starts(_ words: String) -> NSPredicate { NSPredicate(format: "label BEGINSWITH %@", words) }

    /// The card on top says so within so many seconds.
    private func now(says words: String, _ seconds: Double = 10) -> Bool {
        let card = app.descendants(matching: .any).matching(identifier: "now").firstMatch
        return wait(NSPredicate(format: "label CONTAINS %@", words), card, seconds)
    }

    /// Waits for the sound and says how long it took: the first one takes a simulator long.
    private func sound() -> Bool {
        let start = Date()
        for _ in 0..<12 {
            let isOn = now(says: "Playing")
            print("SOUND: \(isOn) after \(Int(-start.timeIntervalSinceNow)) s, \(app.descendants(matching: .any)["now"].firstMatch.label)")
            if isOn { return true }
        }
        return false
    }

    private func find(_ words: String, _ seconds: Double) -> XCUIElement? {
        let wanted = NSPredicate(format: "label CONTAINS[c] %@ OR value CONTAINS[c] %@", words, words)
        let thing = app.descendants(matching: .any).matching(wanted).firstMatch
        return thing.waitForExistence(timeout: seconds) ? thing : nil
    }

    private func see(_ words: String, _ seconds: Double = 10, line: UInt = #line) {
        if find(words, seconds) == nil { miss("missing: \(words)", line) }
    }

    private func gone(_ words: String, line: UInt = #line) {
        sleep(1)
        if app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch.exists {
            miss("still there: \(words)", line)
        }
    }

    private func tap(_ name: String, line: UInt = #line) {
        // A row says its value after its name.
        let named = NSPredicate(format: "label == %@ OR label BEGINSWITH %@", name, name + ", ")
        let button = app.buttons.matching(named).firstMatch
        for turn in 0..<4 {
            // A list makes only the rows it shows.
            if button.waitForExistence(timeout: turn == 0 ? 10 : 1) {
                if button.isHittable { return button.tap() }
                // The button of a menu says it cannot be hit; a finger on it can.
                let screen = app.windows.firstMatch.frame, bar = app.navigationBars.firstMatch.frame.maxY
                if button.isEnabled, (bar..<screen.maxY).contains(button.frame.midY), screen.width > button.frame.midX {
                    return button.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
                }
            }
            app.swipeUp()
        }
        miss("nothing to tap: \(name)", line)
        for _ in 0..<3 { app.swipeDown() }    // the next step looks for its button from the top
    }

    private func flip(_ name: String, line: UInt = #line) {
        let row = app.switches.matching(starts(name)).firstMatch
        for _ in 0..<4 where !(row.exists && row.isHittable) { app.swipeUp() }
        if !row.exists { return miss("no switch: \(name)", line) }
        let knob = row.switches.firstMatch
        (knob.exists ? knob : row).tap()
        if row.value as? String != "1" { miss("not on: \(name)", line) }
    }

    private func type(_ words: String) {
        let field = app.textFields.firstMatch
        field.tap()
        field.typeText(words)
    }

    private func back() { app.navigationBars.buttons.firstMatch.tap() }

    /// As another app opens a link; the system may ask first.
    private func open(_ link: String) {
        XCUIDevice.shared.system.open(URL(string: link)!)
        let ask = XCUIApplication(bundleIdentifier: "com.apple.springboard").alerts.buttons["Open"]
        if ask.waitForExistence(timeout: 1) { ask.tap() }
    }

    private func picture(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func miss(_ what: String, _ line: UInt) {
        XCTFail(what, line: line)
        print(app.debugDescription)
        picture("missing-\(line)")
    }

    private func left(_ what: String) {
        print("NOT TRIED: \(what)")
        picture("not-tried")
    }
}
