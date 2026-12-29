import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// The service is full now, and may not be in a second.
struct BusyError: Error {}

enum Net {
    static let userAgent = "radiolet/0.1"

    private static let session: URLSession = {
        let settings = URLSessionConfiguration.ephemeral
        settings.timeoutIntervalForRequest = 10
        settings.timeoutIntervalForResource = 30
        return URLSession(configuration: settings)
    }()

    /// The whole body; fails when there is nothing, or more than `most` bytes: a picture or an answer is small.
    static func download(_ address: String, most: Int = 200_000, agent: String = Net.userAgent) async throws -> Data {
        guard address.hasPrefix("http://") || address.hasPrefix("https://"), let url = URL(string: address) else {
            throw URLError(.badURL)
        }
        var request = URLRequest(url: url)
        request.setValue(agent, forHTTPHeaderField: "User-Agent")
        #if canImport(FoundationNetworking)
        let (body, response) = try await session.data(for: request)
        #else
        let (body, response) = try await session.bytes(for: request)
        #endif
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if status == 503 { throw BusyError() }
        guard (200..<300).contains(status) else { throw URLError(.badServerResponse) }
        var all = [UInt8]()
        #if canImport(FoundationNetworking)
        all = Array(body.prefix(most + 1))
        #else
        for try await byte in body {
            all.append(byte)
            if all.count > most { break }
        }
        #endif
        if all.isEmpty { throw URLError(.zeroByteResource) }
        if all.count > most { throw URLError(.dataLengthExceedsMaximum) }
        return Data(all)
    }

    /// An answer in JSON; these are larger than pictures.
    static func ask<T: Decodable>(_ type: T.Type, _ address: String, agent: String = Net.userAgent) async throws -> T {
        try JSONDecoder().decode(type, from: await download(address, most: 3_000_000, agent: agent))
    }
}

/// What the search knew about a station: two capital letters or nothing, and a few genres.
struct Info: Codable, Equatable {
    let country: String
    let tags: [String]

    /// Both come from the network, so only what has the expected shape is kept.
    init(_ country: String, _ tags: String) {
        let isCode = country.utf8.count == 2 && country.utf8.allSatisfy { (65...90).contains($0) || (97...122).contains($0) }
        self.country = isCode ? country.uppercased() : ""
        self.tags = Array(tags.components(separatedBy: ",").map { $0.withoutControls.trimmed.lowercased() }
            .filter { !$0.isEmpty && $0.count <= 32 }.prefix(5))
    }
}

/// A station as the directory describes it.
struct Found: Identifiable, Equatable {
    var station: Station
    var info: Info
    /// As the directory has it: "turkish", "english,german", or empty.
    var language = ""
    /// All its tags, before `Info` keeps the first few.
    var tags = ""
    /// Bit rate in kbit/s; 0 when the directory does not know.
    var rate = 0
    var clicks = 0
    /// Why it was found, when that is not plain.
    var why = ""

    var id: String { station.url }

    var detail: String {
        [why, info.country, info.tags.prefix(3).joined(separator: ", "), rate > 0 ? "\(rate) kbps" : ""]
            .filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

/// radio-browser.info.
enum Directory {
    private struct Entry: Decodable {
        let name, url_resolved, tags, countrycode, language, favicon: String?
        let bitrate, clickcount: Int?
    }

    private static let root = "https://all.api.radio-browser.info/json/stations/"
    private static let search = root + "search?hidebroken=true&order=clickcount&reverse=true&limit="

    private static func found(_ address: String) async throws -> [Found] {
        try await Net.ask([Entry].self, address).compactMap { entry in
            guard let station = Stations.make(name: entry.name ?? "", url: entry.url_resolved ?? "") else { return nil }
            return Found(
                station: station, info: Info(entry.countrycode ?? "", entry.tags ?? ""), language: entry.language ?? "",
                tags: entry.tags ?? "", rate: entry.bitrate ?? 0, clicks: entry.clickcount ?? 0
            )
        }.unique(by: \.id)
    }

    private static func at(_ country: String) -> String { country.isEmpty ? "" : "&countrycode=" + country.escaped }

    /// By name, everywhere or in one country.
    static func named(_ words: String, _ country: String) async throws -> [Found] {
        try await found(search + "100&name=" + words.escaped + at(country))
    }

    /// The most played stations of a country.
    static func popular(_ country: String) async throws -> [Found] {
        try await found(search + "40" + at(country))
    }

    /// The most played stations of a genre, in a country, or in English anywhere when it is nil.
    static func tagged(_ tag: String, _ country: String?) async throws -> [Found] {
        try await found(search + "40&tagExact=true&tag=" + tag.escaped + (country.map(at) ?? "&language=english"))
    }

    /// Whether the directory may be asked about a stream by its address: not when that has a password or a key
    /// in it, nor when it leads into a home network. The same rule as in net.rs, net.js and Net.kt.
    static func mayAsk(_ url: String) -> Bool {
        let parts = url.components(separatedBy: "/")
        guard parts.count > 2, !url.contains(where: { "?#@".contains($0) }) else { return false }
        let host = parts[2].components(separatedBy: ":")[0].lowercased()
        let atHome = #"^(10|127|192\.168|169\.254|172\.(1[6-9]|2\d|3[01]))\.|\.(local|lan|home|internal)$"#
        return host.contains(".") && host.range(of: atHome, options: .regularExpression) == nil
    }

    private static func byAddress(_ station: Station) -> String? {
        mayAsk(station.url) ? root + "byurl?url=" + station.url.escaped : nil
    }

    /// What the directory knows of a station of the list: by its address, or else by its name.
    static func describe(_ station: Station, _ country: String) async throws -> Info? {
        func best(_ all: [Found]) -> Info? { (all.first { !$0.info.tags.isEmpty } ?? all.first)?.info }
        if let address = byAddress(station), let info = best(try await found(address)) { return info }
        let named = try await found(search + "40&name=" + station.name.escaped + at(country))
        return best(named.filter { $0.station.name.lowercased() == station.name.lowercased() })
    }

    /// The address of the station's logo: by its stream address, or else by its exact name.
    static func logo(_ station: Station) async throws -> String? {
        for address in [byAddress(station), search + "10&nameExact=true&name=" + station.name.escaped].compactMap({ $0 }) {
            let logos = try await Net.ask([Entry].self, address).compactMap(\.favicon)
            if let logo = logos.first(where: { $0.hasPrefix("http://") || $0.hasPrefix("https://") }) { return logo }
        }
        return nil
    }
}

/// MusicBrainz takes one question a second from an address, so everyone waits here for their turn. When it is
/// full it refuses most questions. It asks a program for a way to reach its makers.
actor Brainz {
    static let shared = Brainz()
    private var free = Date.distantPast

    private func turn() async throws {
        let mine = max(Date(), free)
        free = mine.addingTimeInterval(1.1)
        try await Task.sleep(nanoseconds: UInt64(max(0, mine.timeIntervalSinceNow) * 1_000_000_000))
    }

    /// Asks up to `tries` times, as long as the task is not cancelled.
    func ask<T: Decodable & Sendable>(_ type: T.Type, _ path: String, tries: Int) async throws -> T {
        for _ in 0..<tries {
            try await turn()
            do {
                let agent = Net.userAgent + " (https://github.com/kalkanozgur/radiolet)"
                return try await Net.ask(type, "https://musicbrainz.org/ws/2/\(path)&fmt=json", agent: agent)
            } catch is BusyError {}
        }
        throw BusyError()
    }
}
