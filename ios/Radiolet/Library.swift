import Combine
import Foundation
import UIKit

/// One value in a file of its own; what cannot be read counts as empty, and a lost write does no harm.
private enum Files {
    private static func place(_ name: String) -> URL {
        let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent(name + ".json")
    }

    static func read<T: Decodable>(_ name: String, _ empty: T) -> T {
        (try? JSONDecoder().decode(T.self, from: Data(contentsOf: place(name)))) ?? empty
    }

    static func write<T: Encodable>(_ name: String, _ value: T) {
        try? JSONEncoder().encode(value).write(to: place(name), options: .atomic)
    }
}

/// What a page asks the system to share.
struct Sharing: Identifiable {
    let id = UUID()
    let items: [Any]
}

/// Everything the app keeps, for the screens to follow. Main thread only.
final class Library: ObservableObject {
    static let shared = Library()

    @Published var stations = Stations.load() { didSet { Stations.save(stations) } }
    /// The stations never to suggest again.
    @Published var unwanted = Files.read("unwanted", [Station]()) { didSet { Files.write("unwanted", unwanted) } }
    @Published private(set) var songs = Files.read("songs", [Heard]()) { didSet { Files.write("songs", songs) } }
    @Published private(set) var favorites = Files.read("favorites", [Heard]()) { didSet { Files.write("favorites", favorites) } }
    /// Country and genres by address.
    @Published private(set) var info = Suggest.defaultInfo.merging(Files.read("info", [:])) { $1 } {
        didSet { Files.write("info", info) }
    }
    /// The stations heard to name their songs; learned only from listening.
    @Published private(set) var singing = Files.read("singing", [String]()) { didSet { Files.write("singing", singing) } }
    private var log = Files.read("listening", [Listened]()) { didSet { Files.write("listening", log) } }
    private var artists = Files.read("artists", [Listened]()) { didSet { Files.write("artists", artists) } }
    private var artistGenres = Files.read("genres", [String: Info]()) { didSet { Files.write("genres", artistGenres) } }

    /// A line for the person, shown for a few seconds.
    @Published var notice: String?
    @Published var sharing: Sharing?
    /// A shared link that waits for its answer.
    @Published var received: Share.Item?

    let country = Locale.current.region?.identifier ?? ""

    // MARK: Stations

    private static let lastKey = "last"

    /// The station played last, or the first one; nil when the list is empty.
    var last: Station? {
        let url = Settings.store.string(forKey: Self.lastKey)
        return stations.first { $0.url == url } ?? stations.first
    }

    func isListed(_ station: Station) -> Bool { stations.contains { $0.url == station.url } }

    /// A station only tried out does not replace the last one.
    func remember(_ station: Station) {
        if isListed(station) { Settings.store.set(station.url, forKey: Self.lastKey) }
    }

    func add(_ station: Station) {
        if !isListed(station) { stations.append(station) }
    }

    func learn(_ new: [String: Info]) {
        if !new.isEmpty { info.merge(new) { $1 } }
    }

    /// Two letters of the country, or the first of the name.
    func badge(_ station: Station) -> String {
        let country = info[station.url]?.country ?? ""
        return country.isEmpty ? String(station.name.prefix(1)).uppercased() : country
    }

    /// Asks once in a run for the countries of the stations typed in by hand.
    func learnCountries() async {
        for station in stations where info[station.url]?.country.isEmpty != false && asked.insert(station.url).inserted {
            if let new = try? await Directory.describe(station, country) { learn([station.url: new]) }
        }
    }

    private var asked = Set<String>()

    // MARK: Songs

    func heard(_ song: String, on station: Station) {
        // A dash marks a song; a slogan alone proves nothing.
        if song.contains(" - "), !singing.contains(station.url) { singing = (singing + [station.url]).suffix(500) }
        if Settings.on(Settings.songHistory),
           let all = History.added(songs, Heard(time: History.now(), station: station.name.withoutControls, song: song)) {
            songs = all
            Covers.prune(keeping: songs + favorites)
        }
        if Settings.on(Settings.artists) { hearArtist(song, station) }
    }

    /// Genre and year from when the song was heard before; empty when they are not known.
    func facts(of song: String) -> String {
        let wanted = History.normalize(song)
        return (songs + favorites).last { !$0.facts.isEmpty && History.normalize($0.song) == wanted }?.facts ?? ""
    }

    func describe(_ song: String, _ facts: String) {
        if Settings.on(Settings.songHistory), !facts.isEmpty { songs = History.described(songs, song, facts) }
    }

    func isFavorite(_ song: String) -> Bool { favorites.contains { $0.song == song } }

    func toggleFavorite(_ heard: Heard) {
        var heard = heard
        // The genre and year outlive the history here.
        if heard.facts.isEmpty { heard.facts = songs.last { $0.song == heard.song }?.facts ?? "" }
        favorites = History.toggled(favorites, heard)
    }

    func clearSongs() {
        songs = []
        Covers.prune(keeping: favorites)
    }

    // MARK: Suggestions

    func listened(to station: Station, minutes: Int = 1) {
        if Settings.on(Settings.listening) { log = Suggest.counted(log, station.url, minutes) }
    }

    func forgetListening() {
        log = []
        Task { await Suggestions.shared.forget() }
    }

    func forgetArtists() {
        artists = []
        artistGenres = [:]
    }

    /// Counts the artist of a song that just began, and asks about one artist not asked about yet; the rest have
    /// their turn with the next songs.
    private func hearArtist(_ song: String, _ station: Station) {
        if let artist = Artists.of(song, station: station.name) { artists = Suggest.counted(artists, artist) }
        guard let next = Artists.heard(artists, favorites).first(where: { artistGenres[$0.name] == nil })?.name else { return }
        Task { @MainActor in
            guard let first = try? await Explore.tagged(next, most: 1).first, Settings.on(Settings.artists) else { return }
            let tags = first.name.lowercased() == next.lowercased() ? first.tags : []
            self.artistGenres[next] = Info("", Artists.genres(tags).joined(separator: ","))
        }
    }

    var mind: Mind {
        Mind(
            listed: stations, unwanted: unwanted, log: log, songs: songs, favorites: favorites, info: info,
            artists: Settings.on(Settings.artists) ? Suggest.profile(Artists.heard(artists, favorites), artistGenres) : [],
            taste: Settings.taste, usesHistory: Settings.on(Settings.songHistory), country: country
        )
    }

    // MARK: Sharing

    /// The card with the words and the link under it.
    func share(_ item: Share.Item, station: String, picture: UIImage?) {
        guard let text = Share.caption(item, station: station) else { return }
        sharing = Sharing(items: [ShareCard.draw(item, station: station, picture: picture), text])
    }

    func copy(_ text: String?, _ done: String) {
        guard let text else { return }
        UIPasteboard.general.string = text
        notice = done
    }
}
