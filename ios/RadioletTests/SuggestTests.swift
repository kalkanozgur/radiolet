import XCTest
@testable import Radiolet

/// The cases of android/.../TasteTest.kt and web/app/suggest.test.mjs.
final class SuggestTests: XCTestCase {
    private let base = [Weight("rock", 1)]
    private let day = History.day("2026-12-26 12:00")!

    private func track(_ song: String, _ facts: String = "Jazz · 1980") -> Heard {
        Heard(time: "2026-12-26 12:00", station: "S", song: song, facts: facts)
    }

    private func found(_ url: String, _ tags: String = "rock", clicks: Int = 1, rate: Int = 128, country: String = "TR") -> Found {
        Found(station: Station(name: url, url: url), info: Info(country, tags), tags: tags, rate: rate, clicks: clicks)
    }

    private func same(_ expected: [(String, Double)], _ got: Shares, line: UInt = #line) {
        XCTAssertEqual(expected.map(\.0), got.map(\.name), line: line)
        for (a, b) in zip(expected, got) { XCTAssertEqual(a.1, b.value, accuracy: 1e-9, line: line) }
    }

    func testASlowAnswerDoesNotHoldTheOthersUp() async {
        let start = Date()
        let answers = await together([{ 1 }, { try await Task.sleep(nanoseconds: 5_000_000_000); return 2 }], most: 0.3)
        XCTAssertEqual(answers.map { try? $0.get() }, [1, nil])
        XCTAssertLessThan(Date().timeIntervalSince(start), 3)
    }

    func testAnArtistCountsFromTwoSongsOrAFavoriteOn() {
        let a = track("İz - One")
        same([("rock", 1)], Taste.personal(base, [a, track("iz - ONE")], [], day))
        same([("rock", 1)], Taste.personal(base, [a, track("Other - Two")], [], day))
        same([("rock", 0.65), ("jazz", 0.35)], Taste.personal(base, [a, track("iz - Two")], [], day))
        same([("rock", 0.65), ("jazz", 0.35)], Taste.personal(base, [a], [a], day))
    }

    func testOldSongsFadeAndOddGenresNeverBecomeQuestions() {
        let songs = [track("Band - One"), track("Band - Two")]
        XCTAssertEqual(Taste.personal(base, songs, [], day + 30)[1].value, 0.175, accuracy: 1e-9)
        same([("rock", 1)], Taste.personal(base, songs, [], day + 90))
        let bad = [track("Radio"), track("X - Y", "1990"), track("X - Z", "rock&url=bad"), track("X - N", "News")]
        same([("rock", 1)], Taste.personal(base, [], bad, day))
        XCTAssertEqual(Taste.genre("Rap/Hip Hop"), "hip hop")
    }

    func testOneArtistDoesNotDrownTheOthers() {
        let favorites = [track("A - One"), track("A - Two"), track("B - Three", "Folk")]
        same([("folk", 0.5), ("jazz", 0.5)], Taste.personal([], [], favorites, day))
    }

    func testThePriorityChoosesTheGenres() {
        let song = track("Artist - New")
        func by(_ priority: Taste.Priority, boost: Bool = true) -> Shares {
            Taste(priority: priority, styles: ["dream pop", "not a style"], boostFavorites: boost).shares(
                base, history: [song], favorites: [track("B - Song", "Folk")], day: day, song: song.song, stationTags: ["radio", "metal"]
            )
        }
        XCTAssertEqual(by(.smart)[0].name, "rock")
        XCTAssertEqual(by(.artist)[0].name, "jazz")
        same([("metal", 1)], by(.style))
        same([("dream pop", 0.8), ("folk", 0.2)], by(.preferences))
        same([("dream pop", 1)], by(.preferences, boost: false))
        for priority in Taste.Priority.allCases {
            let plain = Taste(priority: priority, styles: [], boostFavorites: true)
            same([("rock", 1)], plain.shares(base, history: [], favorites: [], day: day, song: "", stationTags: []))
        }
        let six = Array(Taste.styles.suffix(Taste.mostStyles))
        let all = Taste(priority: .preferences, styles: six, boostFavorites: true)
        let shares = all.shares(base, history: [], favorites: [track("A - B")], day: day, song: "", stationTags: [])
        XCTAssertEqual(shares[0].name, "jazz")
        XCTAssertEqual(all.seeds(shares), six)
    }

    func testNextGoesAroundAndRelaxesOnShortLists() {
        let picks = ["a", "b", "c", "d"].map { found($0) }
        func next(_ from: [Found], _ url: String?, _ recent: [Recent] = []) -> String? {
            Taste.next(from, after: url, recent, explore: false)?.id
        }
        XCTAssertEqual(next(picks, "listed"), "a")
        XCTAssertEqual(next(picks, "a"), "b")
        XCTAssertEqual(next(picks, "d"), "a")
        XCTAssertNil(next(Array(picks.prefix(1)), "a"))
        let recent = [Recent(url: "a", tags: []), Recent(url: "b", tags: [], skipped: true), Recent(url: "c", tags: [])]
        XCTAssertEqual(next(picks, "a", recent), "d")
        XCTAssertEqual(next(Array(picks.prefix(3)), "a", recent), "c")
        XCTAssertEqual(next(Array(picks.prefix(2)), "a", recent), "b")
    }

    func testDetoursAndSkipsStarveNoStation() {
        for size in 2...7 {
            let pool = (0..<size).map { found("\($0)", $0 == size - 1 ? "jazz" : "rock") }
            var recent = [Recent]()
            var chosen = Set<String>()
            var now: String?
            for i in 1...50 {
                let pick = Taste.next(pool, after: now, recent, explore: i % 5 == 0)!
                XCTAssertNotEqual(now, pick.id)
                now = pick.id
                chosen.insert(pick.id)
                recent = Array(([Recent(url: pick.id, tags: pick.info.tags, skipped: pick.id == "0")] + recent).prefix(8))
            }
            XCTAssertEqual(chosen.count, size)
        }
    }

    func testAStationJustHeardMovesBackAndAListedOneGoes() {
        let rows = [found("A", clicks: 30), found("B")]
        func best(_ from: [Found], listed: [Station] = [], heard: [String] = []) -> [String] {
            Suggest.best(from, base, listed: listed, home: "TR", heard: heard).map(\.id)
        }
        XCTAssertEqual(best(rows), ["A", "B"])
        XCTAssertEqual(best(rows, heard: ["A"]), ["B", "A"])
        XCTAssertEqual(best([rows[0]], heard: ["A"]), ["A"])
        XCTAssertEqual(best(rows, listed: [Station(name: "x", url: "A")]), ["B"])
        // The same broadcast from another address stays away too.
        XCTAssertEqual(best(rows, listed: [Station(name: "A", url: "elsewhere")]), ["B"])
    }

    func testEveryChosenStyleShowsAStation() {
        let chosen = ["indie rock", "alternative rock", "electronic", "classic rock", "dream pop", "jazz"]
        // Loved songs lean to rock, and rock stations match three styles at once.
        let shares = [Weight("classic rock", 0.33)] + chosen.filter { $0 != "classic rock" }.map { Weight($0, 0.134) }
        let rock = (0..<9).map { found("Rock \($0)", "classic rock, indie rock, alternative rock", clicks: 50 + $0) }
        let rest = ["electronic", "dream pop", "jazz"].map { found($0, $0) }
        let shown = Suggest.best(rock + rest, shares, listed: [], home: "TR", chosen: chosen).map(\.id)
        XCTAssertEqual(shown.count, 7)
        XCTAssertTrue(Set(shown).isSuperset(of: rest.map(\.id)), "\(shown)")
        XCTAssertEqual(shown[0], "Rock 8")
        let again = Suggest.best(rest, shares, listed: [], home: "TR", heard: ["jazz"], chosen: chosen).map(\.id)
        XCTAssertEqual(Set(again), ["electronic", "dream pop", "jazz"])
    }

    func testRecentListeningCountsMoreAndALongDayLess() {
        let log = [Listened(day: 100, name: "old", minutes: 60), Listened(day: 190, name: "new", minutes: 30)]
        XCTAssertEqual(Suggest.liked(log, 190).map(\.name), ["new", "old"])
        let long = [30, 120].map { Listened(day: 100, name: "\($0)", minutes: $0) }
        XCTAssertEqual(Suggest.liked(long, 100), [Weight("120", 60), Weight("30", 30)])
        XCTAssertEqual(Suggest.counted(Suggest.counted([], "a"), "a", 30), [Listened(day: Suggest.today(), name: "a", minutes: 31)])
    }

    func testSuggestionsLeaveOutTalkAndPoorSound() {
        let info = ["a": Info("TR", "pop,rock"), "b": Info("TR", "pop")]
        let profile = Suggest.profile([Weight("a", 1), Weight("b", 1)], info)
        XCTAssertEqual(profile.first, Weight("pop", 0.75))
        func allowed(_ found: Found) -> Bool { Suggest.allowed(found, profile, home: "TR") }
        XCTAssertTrue(allowed(found("Good", "pop")))
        XCTAssertFalse(allowed(found("News FM", "pop")))
        XCTAssertFalse(allowed(found("Thin", "pop", rate: 32)))
        XCTAssertFalse(allowed(found("Far", "pop", country: "FR")))
        XCTAssertEqual(Suggest.sameAs("Metro FM (64 kbps)"), Suggest.sameAs("Radyo Metro"))
        XCTAssertEqual(Suggest.blend(songs: [Weight("rock", 1)], stations: [Weight("pop", 1)]), [Weight("rock", 0.6), Weight("pop", 0.4)])
    }

    func testSuggestionsMixHomeAndAbroad() {
        func of(_ country: String) -> [Found] { (0..<6).map { found("\(country)\($0)", country: country) } }
        XCTAssertEqual(Suggest.balanced(of("TR") + of("US"), home: "TR").map(\.info.country), ["TR", "TR", "TR", "TR", "US", "US", "US"])
        XCTAssertEqual(Suggest.balanced(of("TR"), home: "TR").count, 4)
    }

    func testTheSettingsKeepTheStylesByTheirPlace() {
        XCTAssertTrue(Taste.styles.count < 32 && Taste.styles.allSatisfy(Suggest.isMusic))
        XCTAssertEqual(Taste.styles[0], "indie rock")
        XCTAssertEqual(Taste.styles[5], "dream pop")
        let before = (Settings.store.integer(forKey: Settings.styles), Settings.store.integer(forKey: Settings.priority))
        Settings.choose(["jazz", "indie rock"])
        XCTAssertEqual(Settings.taste.chosen, ["indie rock", "jazz"])
        XCTAssertTrue(Settings.suggests)
        Settings.choose([])
        XCTAssertFalse(Settings.taste.byHand)
        Settings.store.set(before.0, forKey: Settings.styles)
        Settings.store.set(before.1, forKey: Settings.priority)
    }

    func testEnterFindsNamesThenTheGenreThenTheArtistsGenres() async throws {
        let broad = found("Mix", "a,b,c,d,e,f,g,h,i,j,jazz")
        let (ville, jazz, bop, rock) = (found("Jazzville"), found("Jazz"), found("Bop", "jazz"), found("R"))
        let names = try await Explore.find("Jazz", named: { [ville, jazz, bop] }, tagged: { _ in [broad, bop] }, genres: { [] })
        XCTAssertEqual(names.map(\.id), ["Jazz", "Bop", "Mix", "Jazzville"])
        let artist = try await Explore.find(
            "Can", named: { throw URLError(.timedOut) }, tagged: { $0 == "rock" ? [rock] : [] }, genres: { ["rock"] }
        )
        XCTAssertEqual(artist.count, 1)
        XCTAssertTrue(artist[0].detail.hasPrefix("Can → rock"))
    }

    func testArtistsOfOneNameMustAgree() {
        func shared(_ genres: String...) -> [String] { Explore.shared(genres.map { ("İZ", [$0]) } + [("İzmir", ["Pop"])], "iz") }
        XCTAssertEqual(shared("Rock", "rock"), ["rock"])
        XCTAssertEqual(shared("Rock", "Pop"), [])
    }
}
