import Foundation

/// A song MusicBrainz knows: its artist, the year it came out, and the albums it is on, the likeliest cover first.
struct Track: Equatable {
    let artist: String
    let year: String
    let albums: [String]
}

/// The lower the rank, the likelier it has the cover people know: an official album of the artist's own.
struct Album {
    let id: String
    let rank: Int
    let date: String
}

/// One of the recordings MusicBrainz answers with; `artistId` is its own name for the first artist.
struct Recording {
    let artist: String
    let artistId: String
    let title: String
    let date: String
    let albums: [Album]
}

/// Songs from MusicBrainz, their covers from the Cover Art Archive; the rules of Art.kt.
enum Songs {
    /// Enough while the service refuses four questions of five, as it did when it was measured.
    private static let tries = 12
    private static let mostAlbums = 3

    /// A short genre and a four digit year, one of them alone, or nothing.
    static func facts(genre: String, date: String) -> String {
        let year = String(date.prefix(4))
        let isYear = year.utf8.count == 4 && year.utf8.allSatisfy { (48...57).contains($0) } && year != "0000"
        let name = String(genre.withoutControls.prefix(24)).trimmed
        return [name.prefix(1).uppercased() + name.dropFirst(), isYear ? year : ""].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// The song's words without what stands in brackets, which search engines trip over.
    static func searchWords(_ song: String) -> String {
        func words(_ text: String) -> String {
            text.split(whereSeparator: \.isWhitespace).filter { $0 != "-" && $0 != "–" }.joined(separator: " ")
        }
        let bare = words(song.replacingOccurrences(of: #"\([^()]*\)?|\[[^\[\]]*\]?"#, with: " ", options: .regularExpression))
        return bare.isEmpty ? words(song) : bare
    }

    private static func wordsOf(_ text: String) -> Set<String> {
        let bare = text.lowercased().decomposedStringWithCanonicalMapping.unicodeScalars
            .filter { $0.properties.generalCategory != .nonspacingMark }
        let plain = String(String.UnicodeScalarView(bare)).replacingOccurrences(of: "ı", with: "i")
        return Set(plain.split { !($0.isLetter || $0.isNumber) }.map(String.init))
    }

    /// Without guests and what stands in brackets, which only some write.
    private static func bare(_ text: String) -> String {
        searchWords(text).replacingOccurrences(of: #"\s(feat|ft)\b.*"#, with: "", options: [.regularExpression, .caseInsensitive])
    }

    /// The two names in "Artist - Title"; nil when there are none. What follows a second dash is a remark.
    private static func names(_ song: String) -> (String, String)? {
        let names = song.components(separatedBy: " - ").map(bare)
        guard names.count > 1, !wordsOf(names[0]).isEmpty, !wordsOf(names[1]).isEmpty else { return nil }
        return (names[0], names[1])
    }

    /// The song among the recordings found, or nil: a catalogue this large always finds something. The whole title
    /// has to be the same, and one artist's words all among the other's. Some stations write the title first.
    static func match(_ song: String, _ found: [Recording]) -> Track? {
        guard let names = names(song) else { return nil }
        let (first, second) = (wordsOf(names.0), wordsOf(names.1))
        var same = recordings(found, artist: first, title: second)
        if same.isEmpty { same = recordings(found, artist: second, title: first) }
        guard let artist = same.first?.artistId else { return nil }
        let albums = same.flatMap(\.albums).enumerated().sorted {
            let (a, b) = ($0.element, $1.element)
            return (a.rank, a.date.isEmpty ? "9999" : a.date, $0.offset) < (b.rank, b.date.isEmpty ? "9999" : b.date, $1.offset)
        }
        return Track(
            artist: artist,
            year: same.map(\.date).filter { !$0.isEmpty }.min() ?? "",
            albums: albums.map(\.element.id).unique { $0 }
        )
    }

    private static func recordings(_ found: [Recording], artist: Set<String>, title: Set<String>) -> [Recording] {
        found.filter {
            let credit = wordsOf($0.artist)
            return wordsOf(bare($0.title)) == title && !credit.isEmpty && (credit.isSuperset(of: artist) || artist.isSuperset(of: credit))
        }
    }

    private struct Answer: Decodable {
        struct Item: Decodable {
            let title: String?
            let firstReleaseDate: String?
            let artistCredit: [Credit]
            let releases: [Release]?

            enum CodingKeys: String, CodingKey {
                case title, releases, firstReleaseDate = "first-release-date", artistCredit = "artist-credit"
            }
        }

        struct Credit: Decodable {
            struct Artist: Decodable { let id: String }
            let name: String?
            let artist: Artist
        }

        struct Release: Decodable {
            let status, date: String?
            let group: Group
            let artistCredit: [Credit]?

            enum CodingKeys: String, CodingKey {
                case status, date, group = "release-group", artistCredit = "artist-credit"
            }
        }

        struct Group: Decodable {
            let id: String
            let kind: String?
            let others: [String]?

            enum CodingKeys: String, CodingKey { case id, kind = "primary-type", others = "secondary-types" }
        }

        let recordings: [Item]
    }

    private static func album(_ release: Answer.Release) -> Album {
        let others = release.group.others ?? []
        let mixed = others.contains("Compilation") || release.artistCredit?.contains { $0.name == "Various Artists" } == true
        let kind = ["Album": 0, "Single": 1, "EP": 1][release.group.kind ?? ""] ?? 2
        let rank = (release.status == "Official" ? 0 : 12) + (mixed ? 6 : 0) + (others.isEmpty ? 0 : 3) + kind
        return Album(id: release.group.id, rank: rank, date: release.date ?? "")
    }

    /// What MusicBrainz knows of "Artist - Title"; nil when nothing. It may take `tries` seconds.
    static func find(_ song: String, tries: Int = Songs.tries) async throws -> Track? {
        guard let names = names(song) else { return nil }
        // What means something in the service's query language.
        func plain(_ name: String) -> String {
            History.normalize(name.replacingOccurrences(of: #"[-+&|!(){}\[\]^"~*?:\\/]"#, with: " ", options: .regularExpression))
        }
        func question(_ artist: String, _ title: String) -> String { "(recording:\"\(title)\" AND artist:(\(artist)))" }
        let (first, second) = (plain(names.0), plain(names.1))
        let query = question(first, second) + " OR " + question(second, first)
        // Famous songs have hundreds of recordings, and the one people know may be anywhere among the first hundred.
        let answer = try await Brainz.shared.ask(Answer.self, "recording?limit=100&query=" + query.escaped, tries: tries)
        return match(song, answer.recordings.compactMap { item in
            guard let artist = item.artistCredit.first?.artist.id else { return nil }
            return Recording(
                artist: item.artistCredit.compactMap(\.name).joined(separator: " "), artistId: artist, title: item.title ?? "",
                date: item.firstReleaseDate ?? "", albums: (item.releases ?? []).map(album)
            )
        })
    }

    private struct Genres: Decodable {
        struct Genre: Decodable {
            let name: String
            let count: Int
        }

        let genres: [Genre]
    }

    /// The genre most people give an artist, rather one the station directory has too; empty when there is none.
    static func likeliest(_ genres: [(String, Int)]) -> String {
        func weight(_ genre: (String, Int)) -> (Int, Int) { (genre.1, Taste.styles.contains(genre.0) ? 1 : 0) }
        return genres.reduce(nil as (String, Int)?) { best, next in best.map { weight($0) >= weight(next) } == true ? best : next }?.0 ?? ""
    }

    static func genre(of track: Track) async throws -> String {
        let answer = try await Brainz.shared.ask(Genres.self, "artist/\(track.artist)?inc=genres", tries: tries)
        return likeliest(answer.genres.map { ($0.name, $0.count) })
    }

    /// The cover of the first album that has one in the Cover Art Archive; nil when none has.
    static func cover(of track: Track) async -> Data? {
        for album in track.albums.prefix(mostAlbums) {
            if let cover = try? await Net.download("https://coverartarchive.org/release-group/\(album)/front-250") { return cover }
        }
        return nil
    }

    /// Whether Deezer's open catalogue knows the song: the shops themselves do not tell a program.
    static func isReleased(_ words: String) async throws -> Bool {
        struct Answer: Decodable { let total: Int }
        return try await Net.ask(Answer.self, "https://api.deezer.com/search?limit=1&q=" + words.escaped).total > 0
    }
}
