import SwiftUI

/// The songs heard, and the favorite ones.
struct HistoryView: View {
    @EnvironmentObject private var library: Library
    @State private var favorites = false

    var body: some View {
        let shown = Array((favorites ? library.favorites : library.songs).reversed())
        List {
            Section {
                Picker(t("history"), selection: $favorites) {
                    Text(t("all_songs")).tag(false)
                    Text(t("favorites")).tag(true)
                }
                .pickerStyle(.segmented)
                if shown.isEmpty {
                    Text(t(favorites ? "no_favorites" : Settings.on(Settings.songHistory) ? "no_songs" : "history_off"))
                        .foregroundStyle(.secondary)
                } else if favorites {
                    // The web app makes the playlist.
                    Link(t("to_spotify"), destination: URL(string: Share.favoritesLink(shown.map(\.song)))!)
                } else {
                    // The favorites stay.
                    Button(t("clear_history"), role: .destructive) { library.clearSongs() }
                }
            }
            Section { ForEach(shown, id: \.self) { row($0) } }
        }
        .navigationTitle(t("history"))
        .navigationBarTitleDisplayMode(.inline)
    }

    private func row(_ heard: Heard) -> some View {
        let cover = Covers.image(heard.song)
        let isKept = library.isFavorite(heard.song)
        return HStack {
            Button { openSong(heard.song) } label: {
                HStack(spacing: 12) {
                    Badge(picture: cover, letters: String(heard.station.prefix(1)).uppercased(), side: 48)
                    VStack(alignment: .leading) {
                        Text(heard.song).foregroundStyle(Color.primary)
                        Text([heard.station, heard.facts, String(heard.time.dropFirst(5))].filter { !$0.isEmpty }.joined(separator: " · "))
                            .font(.footnote).foregroundStyle(Color.secondary)
                    }
                    Spacer(minLength: 0)
                }
                .multilineTextAlignment(.leading)
                .contentShape(Rectangle())
            }
            .contextMenu { SongMenu(song: heard.song, station: heard.station, picture: cover) }
            Button { library.toggleFavorite(heard) } label: {
                Image(systemName: isKept ? "heart.fill" : "heart").frame(width: 44, height: 44)
            }
            .accessibilityLabel(t(isKept ? "unlike" : "like", heard.song))
        }
        .buttonStyle(.borderless)
    }
}
