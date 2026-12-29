import Foundation

/// Choices kept between starts. Look and language follow the system.
enum Settings {
    /// Start the last station when the app is opened.
    static let playOnOpen = "play_on_open"
    /// Ask MusicBrainz for genre, year and cover of each song, and with iTunes for an artist searched with Enter.
    static let covers = "covers"
    /// Keep the list of songs heard.
    static let songHistory = "song_history"
    /// Keep how long each station is heard, for the suggestions.
    static let listening = "listening"
    /// Ask MusicBrainz what the artists heard play, for the suggestions.
    static let artists = "artist_genres"
    /// Next goes on to a suggestion instead of the next station of the list.
    static let smartNext = "smart_next"
    /// What suggestions are chosen by, one of `Taste.Priority`.
    static let priority = "next_priority"
    /// The genres picked by hand, a bit for each of `Taste.styles`.
    static let styles = "next_styles"
    static let boostFavorites = "boost_favorites"
    static let reduceRepeats = "reduce_repeats"
    /// A place in `services`.
    static let service = "service"
    /// The edition of the guide seen last.
    static let guideSeen = "guide_seen"

    static let store: UserDefaults = {
        UserDefaults.standard.register(defaults: [covers: true, songHistory: true, boostFavorites: true, reduceRepeats: true])
        return .standard
    }()

    static func on(_ key: String) -> Bool { store.bool(forKey: key) }

    static var taste: Taste {
        let chosen = store.integer(forKey: styles)
        return Taste(
            priority: Taste.Priority(rawValue: store.integer(forKey: priority)) ?? .smart,
            styles: Taste.styles.enumerated().filter { chosen >> $0.offset & 1 == 1 }.map(\.element),
            boostFavorites: on(boostFavorites)
        )
    }

    static func choose(_ picked: [String]) {
        store.set(Taste.styles.enumerated().filter { picked.contains($0.element) }.reduce(0) { $0 | 1 << $1.offset }, forKey: styles)
        if !picked.isEmpty {
            store.set(Taste.Priority.preferences.rawValue, forKey: priority)
        } else if taste.priority == .preferences {
            store.set(Taste.Priority.smart.rawValue, forKey: priority)
        }
    }

    /// Styles picked by hand need no record of the listening.
    static var suggests: Bool { on(listening) || taste.byHand }

    /// The services of the other platforms, in the order of their menu.
    static let services = [
        ("Spotify", "https://open.spotify.com/search/"),
        ("YouTube", "https://www.youtube.com/results?search_query="),
        ("YouTube Music", "https://music.youtube.com/search?q="),
        ("Apple Music", "https://music.apple.com/search?term="),
        ("Bandcamp", "https://bandcamp.com/search?q="),
        ("Discogs", "https://www.discogs.com/search/?q="),
        ("Qobuz", "https://www.qobuz.com/us-en/search/tracks/"),
    ]
    private static let youTube = 1
    /// What no shop has is not worth looking up there.
    private static let shops: Set = [0, 3, 6]

    static var serviceName: String { services[chosenService].0 }

    private static var chosenService: Int { min(max(store.integer(forKey: service), 0), services.count - 1) }

    /// Where to look a song up: the chosen service, or YouTube when record shops do not know it.
    static func search(_ song: String) async -> URL? {
        let words = Songs.searchWords(song)
        var place = chosenService
        // Slow or failed: go by the person's choice.
        if shops.contains(place), case .success(false) = await together([{ try await Songs.isReleased(words) }], most: 3)[0] {
            place = youTube
        }
        return URL(string: services[place].1 + words.escaped)
    }
}
