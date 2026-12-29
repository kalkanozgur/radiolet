import Foundation

/// Minutes a station was heard on one day, or how often an artist was.
struct Listened: Codable, Equatable {
    let day: Int
    let name: String
    var minutes: Int
}

/// Suggested stations and the genres they were chosen by; `fromList` until enough was heard.
struct Picks {
    let found: [Found]
    let liked: String
    let fromList: Bool
    /// What was learned about the stations of the list on the way.
    let learned: [String: Info]
}

/// What the suggestions are made from, as it was when they were asked for.
struct Mind {
    var listed: [Station]
    var unwanted: [Station]
    var log: [Listened]
    var songs: [Heard]
    var favorites: [Heard]
    var info: [String: Info]
    /// What the artists heard play; empty unless that is switched on.
    var artists: Shares
    var taste: Taste
    var usesHistory: Bool
    var country: String
}

/// Suggestions from what was heard, scored as the other apps score them (software/src/suggest.rs, Suggest.kt).
enum Suggest {
    static let keptDays = 90
    static let halfLife = 30.0
    /// Less than this says too little about anyone's taste; a favorite says this much.
    static let enoughMinutes = 30
    /// Stations suggested at a time; each style picked by hand has room for one.
    private static let page = Taste.mostStyles + 1

    private static let emptyTags: Set = ["radio", "radyo", "fm", "music", "müzik", "turkey", "türkiye", "turkiye", "live", "online"]
    private static let talk: Set = [
        "news", "talk", "haber", "haberler", "sport", "sports", "spor", "politics", "podcast",
        "religious", "religion", "quran", "kuran", "christian", "gospel",
    ]
    private static let noise: Set = ["radio", "radyo", "fm", "hd", "hq", "mp3", "aac", "kbps", "live", "64", "128", "192", "320"]

    /// Country and genres of the stations in `Stations.defaults`, in the same order; news has no genre, so talk
    /// does not enter the suggestions.
    static let defaultInfo = Dictionary(uniqueKeysWithValues: zip(Stations.defaults.map(\.url), [
        Info("US", "rock,classic rock"), Info("TR", "rock,classic rock"), Info("DE", "classic rock,rock"),
        Info("US", "classic rock,70s"), Info("US", "new wave,80s"), Info("TR", "alternative,rock"),
        Info("TR", "turkish rock,rock"), Info("TR", ""), Info("TR", ""),
    ]))

    static func day(_ date: Date) -> Int { Int(date.timeIntervalSince1970 / 86400) }

    static func today() -> Int { day(Date()) }

    /// One more of `name` today, an address or an artist.
    static func counted(_ log: [Listened], _ name: String, _ minutes: Int = 1) -> [Listened] {
        var log = log.filter { $0.day + keptDays > today() }
        if let at = log.firstIndex(where: { $0.day == today() && $0.name == name }) {
            log[at].minutes += minutes
        } else {
            log.append(Listened(day: today(), name: name, minutes: minutes))
        }
        return log.suffix(500)
    }

    /// Stations by how much they were listened to lately, most first.
    static func liked(_ log: [Listened], _ day: Int) -> Shares {
        // A radio left on all day should not drown out a daily favorite.
        func minutes(_ heard: Int) -> Double { heard <= 30 ? Double(heard) : (30 * Double(heard)).squareRoot() }
        var all = [String: Double]()
        for one in log { all[one.name, default: 0] += minutes(one.minutes) * pow(0.5, Double(max(0, day - one.day)) / halfLife) }
        return ranked(all)
    }

    static func ranked(_ all: [String: Double]) -> Shares {
        all.map { Weight($0.key, $0.value) }.sorted { $0.value == $1.value ? $0.name < $1.name : $0.value > $1.value }
    }

    /// The share of each genre in what was heard, largest first; the shares add up to 1.
    static func profile(_ liked: Shares, _ info: [String: Info]) -> Shares {
        var tags = [String: Double]()
        for one in liked {
            let music = info[one.name]?.tags.filter(saysSomething) ?? []
            // A station with many tags says less about each of them.
            for tag in music { tags[tag, default: 0] += one.value / Double(music.count) }
        }
        let total = tags.values.reduce(0, +)
        return ranked(tags.mapValues { $0 / total })
    }

    /// Songs say more than the station they came from; either alone stands for both.
    static func blend(songs: Shares, stations: Shares) -> Shares {
        if songs.isEmpty { return stations }
        if stations.isEmpty { return songs }
        var all = [String: Double]()
        for one in songs { all[one.name, default: 0] += 0.6 * one.value }
        for one in stations { all[one.name, default: 0] += 0.4 * one.value }
        return ranked(all)
    }

    private static func words(_ text: String) -> [String] {
        text.replacingOccurrences(of: "İ", with: "i").lowercased().split { !($0.isLetter || $0.isNumber) }.map(String.init)
    }

    private static func isTalk(_ text: String) -> Bool { words(text).contains(where: talk.contains) }

    /// "Radio" and the like are on every station.
    static func saysSomething(_ tag: String) -> Bool { !emptyTags.contains(tag) }

    static func isMusic(_ tag: String) -> Bool { saysSomething(tag) && !isTalk(tag) }

    /// Turkish and English are understood here.
    private static func isSpoken(_ language: String) -> Bool { language.contains("turkish") || language.contains("english") }

    private static func fits(_ info: Info, _ profile: Shares) -> Double {
        min(1, profile.filter { info.tags.contains($0.name) }.reduce(0) { $0 + $1.value })
    }

    /// `chosen` styles were picked by hand: one of them is enough.
    static func allowed(_ found: Found, _ profile: Shares, home: String, chosen: [String] = []) -> Bool {
        let talked = profile.filter { isTalk($0.name) }.reduce(0) { $0 + $1.value }
        let least = min(profile.first?.value ?? 0, 0.2)
        return (talked >= 0.1 || !(isTalk(found.tags) || isTalk(found.station.name)))
            && found.tags.components(separatedBy: ",").filter { !$0.trimmed.isEmpty }.count <= 10
            && !(1...47).contains(found.rate)
            && (found.info.country == home || isSpoken(found.language))
            && (fits(found.info, profile) >= least || chosen.contains(where: found.info.tags.contains))
    }

    private static func score(_ found: Found, _ profile: Shares, home: String, most: Int) -> Double {
        let count = found.tags.components(separatedBy: ",").map(\.trimmed).filter { !$0.isEmpty && saysSomething($0) }.count
        // Three at least, so one lucky tag does not count as a pure station.
        let purity = Double(profile.filter { found.info.tags.contains($0.name) }.count) / Double(max(count, 3))
        let place = found.info.country == home || isSpoken(found.language) ? 1 : found.language.isEmpty ? 0.5 : 0
        let popular = log(1 + Double(found.clicks)) / log(2 + Double(most))
        return 0.6 * fits(found.info, profile) + 0.2 * min(purity, 1) + 0.1 * place + 0.1 * popular
    }

    /// What makes two entries the same broadcast.
    static func sameAs(_ name: String) -> String {
        let bare = words(name.halves(at: "(")?.0 ?? name).filter { !noise.contains($0) }.joined(separator: " ")
        return bare.isEmpty ? name.lowercased() : bare
    }

    /// Neither home nor the rest of the world fills the whole page.
    static func balanced(_ found: [Found], home: String) -> [Found] {
        let kept = Set((found.filter { $0.info.country == home }.prefix(4) + found.filter { $0.info.country != home }.prefix(4)).map(\.id))
        return Array(found.filter { kept.contains($0.id) }.prefix(page))
    }

    /// The best of each broadcast that is not `listed`, the best first; `heard` ones move back. Of the styles
    /// `chosen` by hand each shows its best station before any shows a second.
    static func best(
        _ found: [Found], _ shares: Shares, listed: [Station], home: String, heard: [String] = [], chosen: [String] = []
    ) -> [Found] {
        let fit = found.filter { allowed($0, shares, home: home, chosen: chosen) }
        let most = fit.map(\.clicks).max() ?? 0
        var names = Set(listed.map { sameAs($0.name) })
        var urls = Set(listed.map(\.url))
        let scored = fit.enumerated().map { place, found in
            (found, score(found, shares, home: home, most: most) - (heard.contains(found.id) ? 0.5 : 0), place)
        }
        let ordered = scored.sorted { $0.1 == $1.1 ? $0.2 < $1.2 : $0.1 > $1.1 }.map(\.0)
            .filter { !urls.contains($0.id) && names.insert(sameAs($0.station.name)).inserted && urls.insert($0.id).inserted }
        if chosen.isEmpty { return balanced(ordered, home: home) }
        let first = chosen.compactMap { style in ordered.first { $0.info.tags.contains(style) } }
        return Array((first + ordered).unique(by: \.id).prefix(page))
    }
}

/// Asks the directory for what the taste wants, and keeps its answers for a while.
actor Suggestions {
    static let shared = Suggestions()

    /// The last stations the directory gave, for what and when; they are ranked anew each time.
    private var last: (key: String, at: Date, pool: [Found])?
    /// Stations asked about in this run, whether or not the directory had genres for them.
    private var described = Set<String>()

    /// Stations of the genres liked; `song` and `url` are what is on, `heard` what was just discovered.
    func picks(_ mind: Mind, song: String, url: String?, heard: [String]) async throws -> Picks {
        var log = mind.log
        // Those from before facts were kept with them.
        let favorites = mind.favorites.map { favorite in
            var favorite = favorite
            if favorite.facts.isEmpty { favorite.facts = mind.songs.last { $0.song == favorite.song }?.facts ?? "" }
            return favorite
        }
        // The station a favorite was heard on counts as listened to, once for all its songs.
        for name in Set(favorites.map(\.station)) {
            guard let station = mind.listed.first(where: { $0.name == name }) else { continue }
            log.append(Listened(day: Suggest.today(), name: station.url, minutes: Suggest.enoughMinutes))
        }
        // Until enough was heard, the list itself says what is liked.
        let enough = log.reduce(0) { $0 + $1.minutes } >= Suggest.enoughMinutes
        let listed = mind.listed.map { Weight($0.url, 1) }
        let stations = enough ? Suggest.liked(log, Suggest.today()) : listed
        var info = mind.info
        var learned = [String: Info]()
        // Styles picked by hand need nothing known about the stations.
        for liked in mind.taste.byHand ? [] : stations.prefix(5) {
            guard let station = mind.listed.first(where: { $0.url == liked.name }), info[station.url]?.tags.isEmpty != false,
                  !described.contains(station.url) else { continue }
            // Without an answer the others may say enough.
            guard let new = try? await Directory.describe(station, mind.country) else { continue }
            info[station.url] = new
            learned[station.url] = new
            described.insert(station.url)
        }
        let weighted = Suggest.blend(songs: mind.artists, stations: Suggest.profile(stations, info))
        let base = weighted.isEmpty ? Suggest.profile(listed, info) : weighted
        let shares = mind.taste.shares(
            base, history: mind.usesHistory ? mind.songs : [], favorites: favorites, day: Suggest.today(), song: song,
            stationTags: url.flatMap { info[$0]?.tags } ?? []
        )
        let seeds = mind.taste.seeds(shares)
        let pool = try await pool(seeds, mind.country, everywhere: mind.taste.byHand)
        let best = Suggest.best(
            pool, shares, listed: mind.listed + mind.unwanted, home: mind.country, heard: heard, chosen: mind.taste.chosen
        )
        let found = best.map { found in
            var found = found
            if let match = shares.first(where: { found.info.tags.contains($0.name) }) { found.why = t("match", match.name) }
            return found
        }
        let own = (enough && !weighted.isEmpty) || shares != base
        return Picks(found: found, liked: seeds.prefix(2).joined(separator: ", "), fromList: !own, learned: learned)
    }

    private func pool(_ genres: [String], _ country: String, everywhere: Bool) async throws -> [Found] {
        let key = "\(country) \(everywhere) \(genres)"
        if let last, last.key == key, Date().timeIntervalSince(last.at) < 6 * 3600 { return last.pool }
        var questions = [() async throws -> [Found]]()
        for tag in genres {
            questions.append { try await Directory.tagged(tag, everywhere ? "" : nil) }
            if !everywhere, !country.isEmpty { questions.append { try await Directory.tagged(tag, country) } }
        }
        let answers = await together(questions)
        let pool = answers.flatMap { (try? $0.get()) ?? [] }.unique(by: \.id)
        let failed = answers.filter { (try? $0.get()) == nil }
        if let first = failed.first, failed.count == answers.count { _ = try first.get() }
        if !pool.isEmpty, failed.isEmpty { last = (key, Date(), pool) }
        return pool
    }

    func forget() { last = nil }
}

/// The artists of the songs heard and the genres MusicBrainz gives them, for the suggestions; the rules of Artists.kt.
enum Artists {
    /// Only the most heard artists count.
    static let counted = 8

    /// An artist's tags as the station directory spells them; anything else is dropped.
    private static let genres = [
        ("turkish pop", "turkish pop"), ("arabesk", "arabesk"), ("folk", "folk"), ("hip hop", "hip hop"), ("rap", "hip hop"),
        ("metal", "metal"), ("rock", "rock"), ("grunge", "rock"), ("jazz", "jazz"), ("classical", "classical"),
        ("electro", "electronic"), ("dance", "dance"), ("pop", "pop"), ("blues", "blues"),
    ]

    /// The artist of an "Artist - Song" title; none for adverts, programme names and web addresses.
    static func of(_ title: String, station: String) -> String? {
        let artist = History.parts(title).artist.trimmed
        let lower = artist.lowercased()
        let isName = (2...60).contains(artist.count) && lower != station.lowercased()
            && !["http", "www.", ".com", "reklam"].contains(where: lower.contains)
        return isName ? artist.withoutControls : nil
    }

    /// The first match only, so "turkish pop" does not count as "pop" as well.
    static func genres(_ tags: [String]) -> [String] {
        tags.compactMap { tag in genres.first { tag.lowercased().contains($0.0) }?.1 }.unique { $0 }
    }

    /// Most heard first; a favorite counts like half an hour of listening.
    static func heard(_ log: [Listened], _ favorites: [Heard]) -> Shares {
        let loved = favorites.compactMap { of($0.song, station: $0.station) }
            .map { Listened(day: Suggest.today(), name: $0, minutes: Suggest.enoughMinutes) }
        return Array(Suggest.liked(log + loved, Suggest.today()).prefix(counted))
    }
}
