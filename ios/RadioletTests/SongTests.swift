import XCTest
@testable import Radiolet

/// The cases of android/.../HistoryTest.kt.
final class SongTests: XCTestCase {
    private func heard(_ song: String, _ station: String = "S", facts: String = "") -> Heard {
        Heard(time: "d", station: station, song: song, facts: facts)
    }

    func testSongsAreKeptOnceInOrderAndNotForever() {
        let one = History.added([], heard("One"))!
        XCTAssertNil(History.added(one, heard("One")))
        let told = History.described(History.added(one, heard("Two"))!, "One", "Pop")
        XCTAssertEqual(told.map(\.facts), ["Pop", ""])
        // Another station played in between: only the new copy stays, with what was known.
        XCTAssertEqual(History.added(told, heard("ONE ", "T")), [heard("Two"), heard("ONE ", "T", facts: "Pop")])
        var full = [Heard]()
        for i in 0...204 { full = History.added(full, heard("\(i)"))! }
        XCTAssertEqual(full.count, 200)
        XCTAssertEqual(full[0].song, "5")
    }

    func testAFavoriteIsInOnceAndTheSecondTimeTakesItOut() {
        let both = History.toggled(History.toggled([], heard("One")), heard("Two"))
        XCTAssertEqual(History.toggled(both, heard("One", "other")), [heard("Two")])
    }

    func testSearchWordsAndFacts() {
        XCTAssertEqual(Songs.searchWords("A - B (Radio Edit) [x]"), "A B")
        XCTAssertEqual(Songs.searchWords("(Intro)"), "(Intro)")
        XCTAssertEqual(Songs.facts(genre: "Pop", date: "2001-07-05"), "Pop · 2001")
        XCTAssertEqual(Songs.facts(genre: "", date: "0000-00-00"), "")
        XCTAssertEqual(History.parts("A - B - C").title, "B - C")
        XCTAssertEqual(History.parts("Haberler").artist, "")
    }

    func testTheCoverIsOfTheSongAskedFor() {
        func found(_ artist: String, _ title: String) -> [Recording] {
            [Recording(artist: artist, artistId: "id", title: title, date: "2001-07-05", albums: [Album(id: "album", rank: 0, date: "2001")])]
        }
        for (song, artist, title) in [
            ("Alessi - London (Radio Edit)", "Alessi Brothers", "London"),
            ("ISIN KARACA - Yetinmeyi Bilir Misin", "Işın Karaca", "Yetinmeyi Bilir misin?"),
            ("Duman feat. Someone - Halo ft. Other - Live", "Duman", "Halo"),
            ("Kuzu Kuzu - Tarkan", "Tarkan", "Kuzu Kuzu"),
        ] { XCTAssertEqual(Songs.match(song, found(artist, title))?.albums, ["album"], song) }
        for (song, artist, title) in [
            ("Athena - Ben Böyleyim", "Athena Ensemble", "Ben"),
            ("Işın Karaca - Yetinmeyi Bilir Misin", "Kâni Karaca", "Yetinmeyi Bilir Misin"),
            ("Winston Wright - Any Day Now", "Elvis Presley", "Any Day Now"),
            ("Haberler", "Haberler", "Haberler"),
        ] { XCTAssertNil(Songs.match(song, found(artist, title)), song) }
    }

    func testTheArtistsOwnFirstAlbumGivesTheCover() {
        func recording(_ date: String, _ albums: [(String, Int, String)]) -> Recording {
            Recording(artist: "A", artistId: "id", title: "B", date: date, albums: albums.map { Album(id: $0.0, rank: $0.1, date: $0.2) })
        }
        let live = recording("1999", [("live", 3, "1998"), ("best", 6, "1997")])
        let first = recording("1984-02", [("again", 0, "2009"), ("undated", 0, ""), ("first", 0, "1984")])
        let track = Songs.match("A - B", [live, first, live])
        XCTAssertEqual(track?.albums, ["first", "again", "undated", "live", "best"])
        XCTAssertEqual(track?.year, "1984-02")
        XCTAssertEqual(Songs.facts(genre: Songs.likeliest([("pop", 2), ("new wave", 5)]), date: "1984-02"), "New wave · 1984")
        XCTAssertEqual(Songs.likeliest([("grunge", 2), ("rock", 2), ("ska punk", 2)]), "rock")
        XCTAssertEqual(Songs.likeliest([]), "")
    }

    func testAStationNamingItselfIsNotASong() {
        XCTAssertTrue(IcyText.isStationName("CGTN TURK", station: "CGTN Türk Radyo"))
        for title in ["Sanatçı - CGTN Türk", "Nostalgia", ""] {
            XCTAssertFalse(IcyText.isStationName(title, station: "CGTN Türk Radyo"), title)
        }
    }

    func testMoreSongTitles() {
        func title(_ text: String) -> String { IcyText.songTitle(Data(text.utf8)) }
        XCTAssertEqual(title("StreamTitle='Guns N' Roses - Don't Cry';StreamUrl='';\0\0"), "Guns N' Roses - Don't Cry")
        XCTAssertEqual(title("StreamTitle='Yarım\0\0"), "Yarım")
        XCTAssertEqual(title("StreamTitle=' - ';"), "")
        XCTAssertEqual(title("StreamUrl='x';"), "")
        XCTAssertEqual(IcyText.songTitle("StreamTitle='Şarkı';".data(using: .windowsCP1254)!), "Şarkı")
    }

    func testOnlyArtistsOfSongsCountAndTheirTagsBecomeGenres() {
        XCTAssertEqual(Artists.of("Tarkan - Kuzu Kuzu", station: "Metro FM"), "Tarkan")
        for title in ["Metro FM - Sabah", "www.radio.com - x", "Haberler"] { XCTAssertNil(Artists.of(title, station: "metro fm"), title) }
        XCTAssertEqual(Artists.genres(["Turkish", "turkish pop", "alternative rock", "pianist", "grunge"]), ["turkish pop", "rock"])
    }
}
