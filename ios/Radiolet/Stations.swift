import Foundation

struct Station: Codable, Hashable, Identifiable {
    var name: String
    var url: String
    var id: String { url }
}

/// Same list as android/.../Stations.kt and software/src/stations.rs.
enum Stations {
    static let defaults: [Station] = [
        Station(name: "Radio Paradise Rock", url: "https://stream.radioparadise.com/rock-192"),
        Station(name: "ROCK FM", url: "https://rockfm.rockfm.com.tr:9450/stream"),
        Station(name: "Rock Antenne Classic", url: "https://stream.rockantenne.de/classic-perlen/stream/mp3"),
        Station(name: "SomaFM Left Coast 70s", url: "https://ice2.somafm.com/seventies-128-mp3"),
        Station(name: "SomaFM Underground 80s", url: "https://ice6.somafm.com/u80s-128-mp3"),
        Station(name: "Radyo Eksen", url: "https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8"),
        Station(name: "Türk Rock FM", url: "https://yayin5.radyohizmeti.com/8090/stream;"),
        Station(name: "Radyo Sputnik", url: "https://icecast-rian.cdnvideo.ru/voicestm"),
        Station(name: "CGTN Türk Radyo", url: "https://criturk.radyotvonline.net/"),
    ]

    /// Typed or downloaded name and address, cleaned; nil when it would not play.
    static func make(name: String, url: String) -> Station? {
        let address = url.trimmingCharacters(in: .whitespacesAndNewlines)
        guard address.rangeOfCharacter(from: .whitespacesAndNewlines) == nil,
              address.rangeOfCharacter(from: .controlCharacters) == nil,
              let parsed = URL(string: address), let scheme = parsed.scheme?.lowercased(),
              scheme == "http" || scheme == "https" else { return nil }
        // Same steps as Stations.toLine on Android: no control characters or "|", no leading "#".
        let spaced = name.unicodeScalars.map { (c: Unicode.Scalar) -> Character in
            c.properties.generalCategory == .control || c == "|" ? " " : Character(c)
        }
        let clean = String(spaced).trimmingCharacters(in: .whitespaces)
            .drop { $0 == "#" }
            .trimmingCharacters(in: .whitespaces)
        return clean.isEmpty ? nil : Station(name: clean, url: address)
    }

    /// The list file of the other platforms: one "Name | URL" a line; what would not play is left out.
    static func parse(_ text: String) -> [Station] {
        var lines = text.unicodeScalars
        if lines.first == "\u{FEFF}" { lines.removeFirst() }
        return String(lines).split(whereSeparator: \.isNewline).compactMap { line in
            guard let bar = line.firstIndex(of: "|"), line.first(where: { !$0.isWhitespace }) != "#" else { return nil }
            return make(name: String(line[..<bar]), url: String(line[line.index(after: bar)...]))
        }.unique(by: \.url)
    }

    static func text(_ list: [Station]) -> String {
        list.map { "\($0.name) | \($0.url)\n" }.joined()
    }

    private static let key = "stations"

    static func load() -> [Station] {
        guard let data = UserDefaults.standard.data(forKey: key),
              let list = try? JSONDecoder().decode([Station].self, from: data) else { return defaults }
        return list
    }

    static func save(_ list: [Station]) {
        UserDefaults.standard.set(try? JSONEncoder().encode(list), forKey: key)
    }
}
