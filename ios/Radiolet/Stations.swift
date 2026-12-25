import Foundation

struct Station: Codable, Equatable, Identifiable {
    var name: String
    var url: String
    var id: String { url }
}

/// Same list as android/.../Stations.kt and software/src/stations.rs.
enum Stations {
    static let defaults: [Station] = [
        Station(name: "Metro FM", url: "http://22193.live.streamtheworld.com/METRO_FMAAC_SC"),
        Station(name: "Virgin Radio Türkiye", url: "http://29103.live.streamtheworld.com/VIRGIN_RADIO_SC"),
        Station(name: "Süper FM", url: "http://25603.live.streamtheworld.com/SUPER_FMAAC_SC"),
        Station(name: "Radyo Fenomen", url: "https://live.radyofenomen.com/fenomen/128/icecast.audio"),
        Station(name: "Kral FM", url: "https://dygedge2.radyotvonline.net/kralfm/playlist.m3u8"),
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
