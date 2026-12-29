import Foundation

/// A song heard, or a favorite one; `time` is "2026-12-28 14:33" as on the other platforms.
struct Heard: Codable, Hashable {
    var time: String
    var station: String
    var song: String
    var facts = ""
}

/// The rules of the two song lists, those of History.kt; the lists themselves are in `Library`.
enum History {
    private static let kept = 200

    private static let clock: DateFormatter = {
        let format = DateFormatter()
        format.locale = Locale(identifier: "en_US_POSIX")
        format.dateFormat = "yyyy-MM-dd HH:mm"
        return format
    }()

    static func now() -> String { clock.string(from: Date()) }

    /// The number of the day, as `Suggest.today` counts them.
    static func day(_ time: String) -> Int? { clock.date(from: time).map(Suggest.day) }

    /// What makes two titles the same song: stations differ in capitals and spaces.
    static func normalize(_ text: String) -> String {
        text.precomposedStringWithCanonicalMapping.replacingOccurrences(of: "İ", with: "i").lowercased()
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    /// The oldest first; a song heard again moves to the end and keeps its facts. Nil when the same song of the
    /// same station was just written.
    static func added(_ all: [Heard], _ new: Heard) -> [Heard]? {
        if let last = all.last, last.song == new.song, last.station == new.station { return nil }
        let song = normalize(new.song)
        var new = new
        new.facts = all.last { normalize($0.song) == song }?.facts ?? ""
        return (all.filter { normalize($0.song) != song } + [new]).suffix(kept)
    }

    /// Genre and year for the last time the song was heard.
    static func described(_ all: [Heard], _ song: String, _ facts: String) -> [Heard] {
        guard let at = all.lastIndex(where: { $0.song == song }) else { return all }
        var all = all
        all[at].facts = facts.withoutControls
        return all
    }

    /// With the song added, or taken out; a song is a favorite once.
    static func toggled(_ all: [Heard], _ new: Heard) -> [Heard] {
        let others = all.filter { $0.song != new.song }
        return others.count == all.count ? all + [new] : others
    }

    /// The artist and the title of "Artist - Title"; the artist is empty when only one name is there.
    static func parts(_ song: String) -> (artist: String, title: String) { song.halves(at: " - ") ?? ("", song) }
}
