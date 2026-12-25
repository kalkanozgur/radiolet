import XCTest
@testable import Radiolet

final class RadioletTests: XCTestCase {
    func testMakeRejectsWhatWouldNotPlay() {
        XCTAssertNil(Stations.make(name: "X", url: "ftp://a.b/c"))
        XCTAssertNil(Stations.make(name: "X", url: "https://a b.c/d"))
        XCTAssertNil(Stations.make(name: "  ", url: "https://a.b/c"))
    }

    func testMakeCleansName() {
        XCTAssertEqual(Stations.make(name: "# A|B\u{7}", url: "https://x.y/z")?.name, "A B")
        XCTAssertEqual(Stations.make(name: "A\nB", url: " https://x.y/z ")?.name, "A B")
        XCTAssertEqual(Stations.make(name: "A\nB", url: " https://x.y/z ")?.url, "https://x.y/z")
    }

    func testSongTitle() {
        let block = Data("StreamTitle='Tarkan - Kuzu';StreamUrl='';".utf8)
        XCTAssertEqual(IcyText.songTitle(block), "Tarkan - Kuzu")
        XCTAssertEqual(IcyText.songTitle(Data("StreamTitle='A\tB'\0\0".utf8)), "A - B")
        XCTAssertEqual(IcyText.songTitle(Data("StreamTitle='-';".utf8)), "")
        XCTAssertEqual(IcyText.songTitle(Data("nothing".utf8)), "")
    }

    func testStationNameIsNotASong() {
        XCTAssertTrue(IcyText.isStationName("Kral FM", station: "Kral FM"))
        XCTAssertTrue(IcyText.isStationName("KRAL fm", station: "Kral FM"))
        XCTAssertFalse(IcyText.isStationName("Tarkan - Kuzu", station: "Kral FM"))
        XCTAssertFalse(IcyText.isStationName("", station: "Kral FM"))
    }
}
