import Foundation

/// Song name rules, same as android/.../Net.kt.
enum IcyText {
    /// Song name from an ICY block; empty when it has none. UTF-8, or Windows-1254 on older Turkish servers.
    static func songTitle(_ block: Data) -> String {
        let text = String(data: block, encoding: .utf8)
            ?? String(data: block, encoding: .windowsCP1254) ?? ""
        guard let start = text.range(of: "StreamTitle='") else { return "" }
        let rest = text[start.upperBound...]
        var title = String(rest.range(of: "';").map { rest[..<$0.lowerBound] } ?? rest[...])
        if rest.range(of: "';") == nil {
            title = title.trimmingCharacters(in: CharacterSet(charactersIn: "\0'"))
        }
        title = title.trimmingCharacters(in: .whitespaces)
        if title == "-" { return "" }
        return title.replacingOccurrences(of: "\t", with: " - ")
    }

    private static let folds: [Character: Character] = [
        "ç": "c", "ğ": "g", "ı": "i", "ö": "o", "ş": "s", "ü": "u",
    ]

    private static func words(_ text: String) -> [String] {
        let folded = text.lowercased().replacingOccurrences(of: "\u{0307}", with: "")
            .map { folds[$0] ?? $0 }
        return String(folded).split { !($0.isLetter || $0.isNumber) }.map(String.init)
    }

    /// True when the title only repeats the station's name: no dash, and every word of it is in the name.
    static func isStationName(_ title: String, station: String) -> Bool {
        let own = words(title)
        return !title.contains(" - ") && !own.isEmpty && Set(words(station)).isSuperset(of: own)
    }
}
