import XCTest
@testable import Radiolet

/// What comes from outside: links, list files and addresses; the cases of the Android and web tests. And the texts.
final class LinkTests: XCTestCase {
    private let page = Share.page

    func testALinkComesBackAsItWas() {
        for item in [Share.Item(isSong: true, text: "Sezen Aksu - A&B = 100% #1+?"), Share.Item(isSong: false, text: "Radyo Adı")] {
            XCTAssertEqual(Share.parse(Share.link(item)!), item)
        }
        XCTAssertEqual(Share.link(Share.Item(isSong: false, text: "Radyo Adı")), page + "#station=Radyo+Ad%C4%B1")
        // As Windows writes a space, and as the web app hands a link to an app.
        let song = Share.Item(isSong: true, text: "A - B")
        XCTAssertEqual(Share.parse(page + "#song=A%20-%20B"), song)
        XCTAssertEqual(Share.parse("radiolet:#song=A%20-%20B"), song)
        for link in ["radiolet:#song=A+-+B", "radiolet://#song=A%20-%20B", "RADIOLET:///#song=A+-+B"] {
            XCTAssertEqual(Share.parse(URL(string: link)!), song, link)
        }
        XCTAssertNil(Share.parse(URL(string: "other:#song=A+-+B")!))
    }

    func testTheCaptionNamesTheSongAndTheStation() {
        let song = Share.Item(isSong: true, text: "A - B")
        XCTAssertEqual(Share.caption(song, station: "Radyo"), "🎵 A - B\n📻 Radyo\n\(page)#song=A+-+B")
        XCTAssertEqual(Share.caption(song, station: "Ra\u{202e}dyo"), "🎵 A - B\n\(page)#song=A+-+B")
        XCTAssertEqual(Share.caption(Share.Item(isSong: false, text: "Radyo"), station: "Radyo"), "📻 Radyo\n\(page)#station=Radyo")
        XCTAssertNil(Share.caption(Share.Item(isSong: true, text: "a\nb"), station: "Radyo"))
    }

    func testRefusesWhatIsNotAShareLink() {
        for bad in [
            page, page + "#", page + "#song=", page + "#song=%20", page + "#song=%zz", page + "#song=%00a", page + "#song=%FF",
            page + "#song=a%E2%80%AEb", page + "#song=a&station=b", page + "#url=a", "https://example.org/radiolet/#song=a",
            "radiolet://x#song=a", page + "#song=" + String(repeating: "a", count: 513),
        ] { XCTAssertNil(Share.parse(bad), bad) }
    }

    func testFavoritesGoToTheBrowserWithoutWhatItRefuses() {
        let link = Share.favoritesLink(["A&B - Ç+1", "a\u{202e}b", " C - D "])
        XCTAssertEqual(link, page + "?web=1#favorites=A%26B+-+%C3%87%2B1%0AC+-+D")
        XCTAssertNotNil(URL(string: link))
        XCTAssertNotNil(URL(string: Share.feedbackLink(version: "0.3.1", device: "iPhone15,2")))
    }

    func testAListFileComesBackAsItWas() {
        XCTAssertEqual(Stations.parse(Stations.text(Stations.defaults)), Stations.defaults)
        let text = "\u{FEFF}# not | http://x\r\nA | http://a/;\r\nboş\nB | file:///c:/x\n | http://c\nAgain | http://a/;\n"
        XCTAssertEqual(Stations.parse(text), [Station(name: "A", url: "http://a/;")])
    }

    func testPrivateAddressesStayHere() {
        for url in [
            "https://radio.example.com/live", "http://46.20.3.204:80/", "http://172.40.1.1/a", "https://home.example.com/x",
        ] { XCTAssertTrue(Directory.mayAsk(url), url) }
        for url in [
            "https://radio.example.com/live?token=abc", "https://user:pass@radio.example.com/live", "https://radio.example.com/live#key",
            "http://192.168.1.20:8000/radio", "http://10.0.0.5/a", "http://127.0.0.1/a", "http://172.16.0.9/a", "http://172.31.0.9/a",
            "http://nas:8000/radio", "http://nas.LOCAL/radio", "http://[fe80::1]:8000/a", "not an address",
        ] { XCTAssertFalse(Directory.mayAsk(url), url) }
    }

    func testBothLanguagesHaveEveryText() throws {
        let app = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("Radiolet")
        func texts(_ language: String) throws -> [String: String] {
            let file = try String(contentsOf: app.appendingPathComponent("\(language).lproj/Localizable.strings"), encoding: .utf8)
            return Dictionary(uniqueKeysWithValues: file.components(separatedBy: "\n").compactMap { $0.halves(at: "\" = \"") })
        }
        let (english, turkish) = (try texts("en"), try texts("tr"))
        XCTAssertEqual(Set(english.keys), Set(turkish.keys))
        for (key, text) in english {
            XCTAssertEqual(text.contains("%@"), turkish[key]?.contains("%@"), key)
        }
        for style in Taste.styles { XCTAssertNotNil(english["\"style." + style], style) }
        for file in try FileManager.default.contentsOfDirectory(atPath: app.path) where file.hasSuffix(".swift") {
            let code = try String(contentsOf: app.appendingPathComponent(file), encoding: .utf8)
            for piece in code.components(separatedBy: " t(\"").dropFirst() + code.components(separatedBy: "(t(\"").dropFirst() {
                let key = piece.components(separatedBy: "\"")[0]
                if !key.contains("\\") { XCTAssertNotNil(english["\"" + key], "\(file): \(key)") }
            }
        }
    }
}
