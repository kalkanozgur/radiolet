import Foundation

/// What Enter in the search finds: names, a genre, and the genre of an artist; the rules of Explore.kt and web/app/net.js.
enum Explore {
    /// A genre with this many stations needs no artist's help.
    private static let many = 40
    /// Seconds the stations already found wait for the music catalogues.
    private static let patience = 4.0

    typealias Artist = (name: String, tags: [String])

    /// What the words look like when they are compared, or nil when they are no question.
    private static func wanted(_ words: String) -> String? {
        let words = History.normalize(words)
        return words.isEmpty || words.count > 120 ? nil : words
    }

    /// Every genre that all artists of this name share: two artists can have one name.
    static func shared(_ artists: [Artist], _ wanted: String) -> [String] {
        let groups = artists.filter { History.normalize($0.name) == wanted }.map { artist in
            artist.tags.map(Taste.genre).filter {
                $0.contains(where: \.isLetter) && $0.count <= 48 && $0 == $0.withoutControls && !$0.contains(",")
            }
        }
        return (groups.first ?? []).filter { tag in groups.allSatisfy { $0.contains(tag) } }.unique { $0 }
    }

    /// The stations that carry the genre first; a long list of tags says little.
    private static func focused(_ found: [Found], _ tag: String) -> [Found] {
        func place(_ found: Found) -> Int {
            found.tags.components(separatedBy: ",").count > 10 ? 2 : found.info.tags.contains(tag) ? 0 : 1
        }
        return (0...2).flatMap { at in found.filter { place($0) == at } }
    }

    /// Exact names and the genre before the stations of the artist's genres, then the other names.
    static func find(
        _ words: String,
        named: @escaping () async throws -> [Found],
        tagged: @escaping (String) async throws -> [Found],
        genres: () async -> [String]
    ) async throws -> [Found] {
        guard let wanted = wanted(words) else { return [] }
        let answers = await together([named, { try await tagged(wanted) }])
        let names = try? answers[0].get()
        let direct = try? answers[1].get()
        if names == nil, direct == nil { _ = try answers[0].get() }
        let byTag = focused(direct ?? [], wanted)
        var found = (names ?? []).filter { History.normalize($0.station.name) == wanted } + byTag
        if byTag.count < many, !wanted.contains(":"), !wanted.contains("@") {
            let others = await genres().filter { $0 != wanted }
            let related = await together(others.map { genre in { try await tagged(genre) } })
            let isLost = related.allSatisfy { (try? $0.get()) == nil }
            if names?.isEmpty != false, found.isEmpty, isLost, let first = related.first { _ = try first.get() }
            for (genre, answer) in zip(others, related) {
                found += focused((try? answer.get()) ?? [], genre).map { one in
                    var one = one
                    one.why = "\(words) → \(genre)"
                    return one
                }
            }
        }
        return (found + (names ?? [])).unique(by: \.id)
    }

    /// The genres of an artist: from the songs heard, or else, when `ask` allows it, from iTunes and MusicBrainz.
    /// None when the two disagree.
    private static func genres(of words: String, heard: [Heard], ask: Bool) async -> [String] {
        guard let wanted = wanted(words) else { return [] }
        let songs = heard.filter { $0.song.contains(" - ") }.map { heard -> Artist in
            (History.parts(heard.song).artist, [heard.facts.halves(at: " · ")?.0 ?? heard.facts])
        }
        let local = shared(songs, wanted)
        if !local.isEmpty || !ask { return local }
        let answers = await together(
            [{ try await shared(iTunes(words), wanted) }, { try await shared(tagged(words), wanted) }], most: patience
        )
        let (primary, tags) = ((try? answers[0].get()) ?? [], (try? answers[1].get()) ?? [])
        guard let first = primary.first else { return Array(tags.prefix(2)) }
        // "Alternative" and "alternative rock" agree.
        return !tags.isEmpty && !tags.contains { $0.contains(first) || first.contains($0) } ? [] : primary
    }

    /// `heard` are the songs whose genres are known here.
    static func search(_ words: String, _ country: String, heard: [Heard], ask: Bool) async throws -> [Found] {
        try await find(
            words,
            named: { try await Directory.named(words, country) },
            tagged: { try await Directory.tagged($0, country) },
            genres: { await genres(of: words, heard: heard, ask: ask) }
        )
    }

    private static func iTunes(_ words: String) async throws -> [Artist] {
        struct Answer: Decodable {
            struct Artist: Decodable { let artistName, primaryGenreName: String? }
            let results: [Artist]
        }
        let address = "https://itunes.apple.com/search?media=music&entity=musicArtist&limit=20&term=" + words.escaped
        return try await Net.ask(Answer.self, address).results.map { ($0.artistName ?? "", [$0.primaryGenreName ?? ""]) }
    }

    private struct Tagged: Decodable {
        struct Artist: Decodable {
            struct Tag: Decodable {
                let name: String
                let count: Int
            }

            let name: String
            let tags: [Tag]?
        }

        let artists: [Artist]
    }

    /// The artists MusicBrainz finds for a name with the tags people gave them, the likeliest first.
    static func tagged(_ name: String, most: Int = 10) async throws -> [Artist] {
        // Quotes and backslashes would end the phrase in the service's query language.
        let phrase = "artist:\"" + name.replacingOccurrences(of: #"["\\]"#, with: " ", options: .regularExpression) + "\""
        let answer = try await Brainz.shared.ask(Tagged.self, "artist?limit=\(most)&query=" + phrase.escaped, tries: 4)
        return answer.artists.map { artist in
            (artist.name, (artist.tags ?? []).filter { $0.count > 0 }.sorted { $0.count > $1.count }.map(\.name))
        }
    }
}
