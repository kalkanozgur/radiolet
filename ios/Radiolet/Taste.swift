import Foundation

/// How much something counts.
struct Weight: Equatable {
    let name: String
    let value: Double

    init(_ name: String, _ value: Double) {
        self.name = name
        self.value = value
    }
}

/// Genres and how much of the taste each one is, largest first.
typealias Shares = [Weight]

/// A station that was discovered, for not coming back to it at once.
struct Recent {
    let url: String
    let tags: [String]
    var skipped = false
}

/// What the person wants the next station chosen by; the rules of Taste.kt and web/app/suggest.js.
struct Taste {
    enum Priority: Int, CaseIterable { case smart, artist, style, preferences }

    /// As the station directory spells them, each with stations there. The settings keep places in here, so new
    /// ones go to the end; the names shown are the texts "style.…".
    static let styles = [
        "indie rock", "psychedelic pop", "alternative rock", "electronic", "classic rock", "dream pop",
        "pop", "rock", "metal", "jazz", "blues", "classical", "hip hop", "rnb", "soul", "house",
        "ambient", "reggae", "latin", "folk", "oldies", "turkish pop", "arabesk", "türkü",
    ]

    /// Each one is a question to the directory.
    static let mostStyles = 6

    let priority: Priority
    let boostFavorites: Bool
    /// The genres picked by hand, when they are what counts.
    let chosen: [String]

    init(priority: Priority, styles: [String], boostFavorites: Bool) {
        self.priority = priority
        self.boostFavorites = boostFavorites
        chosen = priority == .preferences ? Taste.styles.filter(styles.contains) : []
    }

    /// Genres picked by hand are looked for in every country.
    var byHand: Bool { !chosen.isEmpty }

    /// The genres to look for; without what the priority needs, `base` and the songs decide.
    func shares(_ base: Shares, history: [Heard], favorites: [Heard], day: Int, song: String, stationTags: [String]) -> Shares {
        let liked = boostFavorites ? favorites : []
        let personal = Taste.personal(base, history, liked, day)
        if priority == .artist, song.contains(" - ") {
            let artist = Taste.artist(of: song)
            let tracks = (history + liked).filter { $0.song.contains(" - ") && Taste.artist(of: $0.song) == artist && !$0.facts.isEmpty }
            let exact = tracks.last { History.normalize($0.song) == History.normalize(song) }
            return Taste.personal(personal, [], exact.map { [$0] } ?? tracks, day, limit: 0.75)
        }
        if priority == .style {
            let tags = stationTags.filter(Suggest.isMusic).prefix(3)
            if !tags.isEmpty { return tags.map { Weight($0, 1 / Double(tags.count)) } }
        }
        if byHand { return Taste.personal(chosen.map { Weight($0, 1 / Double(chosen.count)) }, [], liked, day, limit: 0.2) }
        return personal
    }

    /// The genres to ask the directory for; what favorites add never pushes out a chosen one.
    func seeds(_ shares: Shares) -> [String] {
        Array((chosen + shares.map(\.name)).unique { $0 }.prefix(byHand ? Taste.mostStyles : 3))
    }

    static func artist(of song: String) -> String { History.normalize(song.halves(at: " - ")?.0 ?? song) }

    /// A catalogue's genre as the station directory spells it: catalogues write "Rap/Hip Hop".
    static func genre(_ name: String) -> String {
        let genre = name.trimmed.lowercased()
        guard let (first, _) = genre.halves(at: "/") else { return genre }
        return Artists.genres([genre]).first ?? first.trimmed
    }

    /// `base` with the genres of the songs mixed in, at most `limit` of the whole. An artist counts from two
    /// different songs or one favorite on, and never for more than three.
    static func personal(_ base: Shares, _ history: [Heard], _ favorites: [Heard], _ day: Int, limit: Double = 0.35) -> Shares {
        var artists = [String: (genres: [String: Double], count: Int)]()
        var seen = Set<String>()
        for (heard, isFavorite) in favorites.map({ ($0, true) }) + history.map({ ($0, false) }) {
            let song = History.normalize(heard.song)
            let genre = genre(heard.facts.halves(at: " · ")?.0 ?? heard.facts)
            guard let (artist, title) = song.halves(at: " - "), !artist.isEmpty, !title.isEmpty, !seen.contains(song),
                  Suggest.isMusic(genre), genre.contains(where: \.isLetter),
                  genre.range(of: #"^[\p{L}\d &./+-]{1,32}$"#, options: .regularExpression) != nil else { continue }
            var weight = 3.0
            if !isFavorite {
                guard let heardOn = History.day(heard.time), (0..<Suggest.keptDays).contains(day - heardOn) else { continue }
                weight = pow(0.5, Double(day - heardOn) / Suggest.halfLife)
            }
            seen.insert(song)
            artists[artist, default: ([:], 0)].count += isFavorite ? 2 : 1
            artists[artist]?.genres[genre, default: 0] += weight
        }
        var gains = [String: Double]()
        for entry in artists.values where entry.count > 1 {
            let most = min(1, 3 / entry.genres.values.reduce(0, +))
            for (genre, weight) in entry.genres { gains[genre, default: 0] += weight * most }
        }
        if gains.isEmpty { return base }
        let total = gains.values.reduce(0, +)
        let part = base.isEmpty ? 1 : limit * min(1, total / 2)
        var all = [String: Double]()
        for share in base { all[share.name] = share.value * (1 - part) }
        for (tag, weight) in gains { all[tag, default: 0] += part * weight / total }
        return Suggest.ranked(all)
    }

    /// The station to go on to from `url`: around the ranking, leaving out what was heard or skipped just now
    /// while there is something else. `explore` looks for another genre than the last two.
    static func next(_ found: [Found], after url: String?, _ recent: [Recent], explore: Bool) -> Found? {
        let start = (found.firstIndex { $0.id == url } ?? -1) + 1
        let choices = (found[start...] + found[..<start]).filter { $0.id != url }
        let preferred = choices.filter { found in !recent.contains { $0.skipped && $0.url == found.id } }
        func age(_ found: Found) -> Int { recent.firstIndex { $0.url == found.id } ?? recent.count }
        // Oldest first, so that a detour does not jump over the same stations for good.
        let fresh = preferred.enumerated().filter { age($0.element) >= min(3, recent.count) }
            .sorted { (-age($0.element), $0.offset) < (-age($1.element), $1.offset) }.map(\.element)
        if explore, fresh.count > 1 {
            let familiar = recent.prefix(2).flatMap(\.tags)
            let other = fresh.first { $0.info.tags.contains { Suggest.saysSomething($0) && !familiar.contains($0) } }
            if let other { return other }
        }
        return fresh.first ?? preferred.first ?? choices.first
    }
}
