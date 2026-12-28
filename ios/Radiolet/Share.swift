import Foundation

/// Links to a song or a station; the same ones as in the other apps (ADR-0006, ADR-0012).
enum Share {
    static let page = "https://kalkanozgur.github.io/radiolet/"
    /// Any page can open the app with this, so nothing in it is trusted and nothing happens before the answer.
    private static let scheme = "radiolet:"

    struct Item: Hashable {
        let isSong: Bool
        let text: String
    }

    /// The same rule as `validTitle` of the web app: nothing that hides or turns the words around.
    private static func isValid(_ text: String) -> Bool {
        !text.trimmed.isEmpty && text.utf16.count <= 512 && !text.unicodeScalars.contains {
            $0.properties.generalCategory == .control || ("\u{202a}"..."\u{202e}").contains($0)
                || ("\u{2066}"..."\u{2069}").contains($0) || $0 == "\u{fffd}"
        }
    }

    private static func form(_ text: String) -> String { text.escaped.replacingOccurrences(of: "%20", with: "+") }

    static func link(_ item: Item) -> String? {
        isValid(item.text) ? "\(page)#\(item.isSong ? "song" : "station")=\(form(item.text.trimmed))" : nil
    }

    /// The web app makes the Spotify playlist; names it would refuse stay here.
    static func favoritesLink(_ songs: [String]) -> String {
        "\(page)?web=1#favorites=" + form(songs.filter(isValid).map(\.trimmed).joined(separator: "\n"))
    }

    static func parse(_ address: String) -> Item? {
        guard let (place, rest) = address.halves(at: "#"), place == page || place == scheme,
              let (kind, value) = rest.halves(at: "="), kind == "song" || kind == "station", !value.contains("&"),
              let text = value.replacingOccurrences(of: "+", with: " ").removingPercentEncoding, isValid(text) else { return nil }
        return Item(isSong: kind == "song", text: text.trimmed)
    }

    /// What the system hands over when a link opens the app.
    static func parse(_ url: URL) -> Item? {
        let address = url.absoluteString
        guard url.scheme?.lowercased() == "radiolet", let (_, rest) = address.halves(at: "#") ?? address.halves(at: "%23") else { return nil }
        return parse(scheme + "#" + rest)
    }

    /// The words that go with a link: the song, where it was heard, and the link itself.
    static func caption(_ item: Item, station: String) -> String? {
        guard let link = link(item) else { return nil }
        let heard = item.isSong && isValid(station) ? "📻 \(station)" : ""
        return [(item.isSong ? "🎵 " : "📻 ") + item.text.trimmed, heard, link].filter { !$0.isEmpty }.joined(separator: "\n")
    }

    /// The page that opens the form for faults and ideas; its answer for this app is "Web / iPhone".
    static func feedbackLink(version: String, device: String) -> String {
        let device = device.replacingOccurrences(of: "[^A-Za-z0-9._-]+", with: "-", options: .regularExpression)
        return "\(page)feedback#web/iOS-\(version)/\(device)"
    }
}
