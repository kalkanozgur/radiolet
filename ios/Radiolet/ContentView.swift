import SwiftUI

/// The pages behind the first one.
enum Page: Hashable {
    case search(String), history, settings, about, guide, styles, unwanted
}

struct ContentView: View {
    @EnvironmentObject private var player: Player
    @EnvironmentObject private var library: Library
    @State private var path = [Page]()
    @State private var editing: Station?
    @State private var deleting: Station?
    @AppStorage(Settings.guideSeen) private var guideSeen = 0

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section { NowCard(open: { path.append(.search("")) }) }
                Section {
                    ForEach(library.stations) { station in
                        StationRow(station: station, edit: { editing = station }, delete: { deleting = station })
                    }
                    if library.stations.isEmpty { Text(t("empty")).foregroundStyle(.secondary) }
                }
            }
            .navigationTitle("RadioLet")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .navigationBarTrailing) {
                    Button { path.append(.search("")) } label: { Label(t("search_title"), systemImage: "magnifyingglass") }
                    Button { path.append(.history) } label: { Label(t("history"), systemImage: "clock") }
                    Button { path.append(.settings) } label: { Label(t("menu"), systemImage: "gearshape") }
                }
            }
            .navigationDestination(for: Page.self) { page in
                switch page {
                case .search(let words): SearchView(words: words)
                case .history: HistoryView()
                case .settings: SettingsView()
                case .about: AboutView()
                case .guide: GuideView()
                case .styles: StylesView()
                case .unwanted: UnwantedView()
                }
            }
        }
        .overlay(alignment: .bottom) { NoticeLine() }
        .sheet(item: $editing) { StationForm(old: $0) }
        .sheet(item: $library.sharing) { ShareSheet(items: $0.items).presentationDetents([.medium, .large]) }
        .alert(t("delete_question", deleting?.name ?? ""), isPresented: isThere($deleting)) {
            Button(t("delete"), role: .destructive) { library.stations.removeAll { $0 == deleting } }
            Button(t("cancel"), role: .cancel) {}
        }
        .alert(question, isPresented: isThere($library.received), presenting: library.received) { item in
            answer(item)
            Button(t("close"), role: .cancel) {}
        }
        .task {
            if guideSeen < GuideView.edition { path = [.guide] }
            if Settings.on(Settings.playOnOpen), !player.playing { player.toggle() }
            await library.learnCountries()
        }
    }

    private var question: String {
        library.received.map { t($0.isSong ? "shared_song" : "shared_station", $0.text) } ?? ""
    }

    /// A shared link says what it is about and does nothing before the answer.
    @ViewBuilder
    private func answer(_ item: Share.Item) -> some View {
        let mine = library.stations.filter { $0.name == item.text }
        if item.isSong {
            Button(t("open_on", Settings.serviceName)) { openSong(item.text) }
        } else if mine.count == 1 {
            Button(t("play")) { player.play(mine[0]) }
        } else {
            Button(t("search_title")) { path = [.search(item.text)] }
        }
    }
}

/// True while there is something to ask about; the answer takes it away.
func isThere<T>(_ value: Binding<T?>) -> Binding<Bool> {
    Binding(get: { value.wrappedValue != nil }, set: { if !$0 { value.wrappedValue = nil } })
}

/// Looks the song up on the chosen service, in its app when that is installed.
func openSong(_ song: String) {
    Task { @MainActor in
        if let url = await Settings.search(song) { await UIApplication.shared.open(url) }
    }
}

/// The song that is on, or the station played last. Rows of their own: in a list a long press belongs to the whole
/// row, and the one on the song would cover the buttons.
private struct NowCard: View {
    let open: () -> Void
    @EnvironmentObject private var player: Player
    @EnvironmentObject private var library: Library

    /// It is on, but only tried out.
    private var tried: Station? { player.current.flatMap { library.isListed($0) ? nil : $0 } }

    var body: some View {
        card.listRowSeparator(.hidden)
        if let tried {
            HStack {
                Button(t("keep_station")) { keep(tried) }
                if Settings.suggests, !library.unwanted.contains(where: { $0.url == tried.url }) {
                    Button(t("never_suggest")) { refuse(tried) }
                }
            }
            .buttonStyle(.bordered)
            .listRowSeparator(.hidden)
        }
        HStack {
            control(player.playing ? "stop" : "play", player.playing ? "stop.fill" : "play.fill") { player.toggle() }
                .font(.largeTitle)
            control("previous", "backward.fill") { player.previous() }
            control(Settings.on(Settings.smartNext) ? "next_pick" : "next", "forward.fill") { player.next() }
            control("discover", "safari") { if Settings.suggests { player.discover() } else { open() } }
                .opacity(player.discovering ? 0.4 : 1)
            heart
            sleep
        }
        .buttonStyle(.borderless)
        // Any larger, the six do not fit next to each other.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    private var card: some View {
        let station = player.current ?? library.last
        let (artist, title) = History.parts(player.song)
        return HStack(spacing: 16) {
            Badge(picture: player.picture, letters: station.map(library.badge) ?? "", side: 96)
            VStack(alignment: .leading, spacing: 4) {
                Text(title.isEmpty ? station?.name ?? "RadioLet" : title).font(.headline).lineLimit(2).minimumScaleFactor(0.6)
                if !artist.isEmpty { Text(artist).font(.subheadline).lineLimit(1) }
                Text(line).font(.footnote).foregroundStyle(.secondary).lineLimit(3)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .contentShape(Rectangle())
        .onTapGesture { if !player.song.isEmpty { openSong(player.song) } }
        .contextMenu {
            if !player.song.isEmpty { SongMenu(song: player.song, station: station?.name ?? "", picture: player.picture) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("now")
        .accessibilityAddTraits(player.song.isEmpty ? [] : .isButton)
    }

    private var line: String {
        let states: [Player.State: String] = [
            .stopped: "stopped", .connecting: "connecting", .lost: "no_answer", .waiting: "waiting", .playing: "playing",
        ]
        let end = player.sleepAt.map { t("sleep_at", $0.formatted(date: .omitted, time: .shortened)) } ?? ""
        return [player.song.isEmpty ? "" : player.current?.name ?? "", t(states[player.state]!), player.facts, end]
            .filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private func control(_ name: String, _ image: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: image).frame(maxWidth: .infinity, minHeight: 44) }
            .accessibilityLabel(t(name))
    }

    /// A tap keeps the song, a long press shares it.
    private var heart: some View {
        let isKept = library.isFavorite(player.song)
        return Menu {
            SongMenu(song: player.song, station: player.current?.name ?? "", picture: player.picture)
        } label: {
            Image(systemName: isKept ? "heart.fill" : "heart").frame(maxWidth: .infinity, minHeight: 44)
        } primaryAction: {
            library.toggleFavorite(Heard(time: History.now(), station: player.current?.name ?? "", song: player.song))
        }
        .disabled(player.song.isEmpty)
        .accessibilityLabel(t(isKept ? "unlike_song" : "like_song"))
    }

    private var sleep: some View {
        Menu {
            ForEach([15, 30, 60], id: \.self) { minutes in
                Button(t("minutes", minutes)) { player.sleep(minutes: minutes) }
            }
            Button(t("sleep_off")) { player.sleep(minutes: 0) }
        } label: {
            Image(systemName: player.sleepAt == nil ? "moon" : "moon.fill").frame(maxWidth: .infinity, minHeight: 44)
        }
        .disabled(!player.playing)
        .accessibilityLabel(t("sleep"))
    }

    private func keep(_ station: Station) {
        library.add(station)
        library.remember(station)
        library.listened(to: station, minutes: Suggest.enoughMinutes)
    }

    /// Goes on to another suggestion, and this one does not come back until the settings say so.
    private func refuse(_ station: Station) {
        library.unwanted.append(station)
        library.notice = t("never_again", station.name)
        player.discover()
    }
}

/// What a long press on a song offers.
struct SongMenu: View {
    let song: String
    let station: String
    let picture: UIImage?
    @EnvironmentObject private var library: Library

    var body: some View {
        let item = Share.Item(isSong: true, text: song)
        Button { library.share(item, station: station, picture: picture) } label: { Label(t("share"), systemImage: "square.and.arrow.up") }
        Button { library.copy(song, t("copied")) } label: { Label(t("copy_song"), systemImage: "doc.on.doc") }
        Button { library.copy(Share.link(item), t("link_copied")) } label: { Label(t("copy_link"), systemImage: "link") }
    }
}

private struct StationRow: View {
    let station: Station
    let edit: () -> Void
    let delete: () -> Void
    @EnvironmentObject private var player: Player
    @EnvironmentObject private var library: Library

    var body: some View {
        let isOn = player.playing && player.current?.url == station.url
        HStack {
            Button { if isOn { player.stop() } else { player.play(station) } } label: {
                HStack(spacing: 12) {
                    Badge(picture: nil, letters: library.badge(station), side: 36)
                    Text(station.name).fontWeight(isOn ? .bold : .regular).foregroundStyle(isOn ? Color.accentColor : .primary)
                    Spacer(minLength: 0)
                    if library.singing.contains(station.url) { Note() }
                }
                .multilineTextAlignment(.leading)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(isOn ? t("row_playing", station.name) : station.name)
            Menu {
                Button(action: edit) { Label(t("edit"), systemImage: "pencil") }
                Button { move(-1) } label: { Label(t("move_up"), systemImage: "arrow.up") }
                Button { move(1) } label: { Label(t("move_down"), systemImage: "arrow.down") }
                Button { share() } label: { Label(t("share"), systemImage: "square.and.arrow.up") }
                Button { library.copy(Share.link(item), t("link_copied")) } label: { Label(t("copy_link"), systemImage: "link") }
                Button(role: .destructive, action: delete) { Label(t("delete"), systemImage: "trash") }
            } label: {
                Image(systemName: "ellipsis").frame(width: 44, height: 44)
            }
            .accessibilityLabel(t("more", station.name))
        }
        .buttonStyle(.borderless)
        .swipeActions { Button(t("delete"), role: .destructive, action: delete) }
    }

    private var item: Share.Item { Share.Item(isSong: false, text: station.name) }

    private func share() {
        Task { @MainActor in library.share(item, station: station.name, picture: await Logos.image(station)) }
    }

    private func move(_ by: Int) {
        guard let at = library.stations.firstIndex(of: station), library.stations.indices.contains(at + by) else { return }
        library.stations.swapAt(at, at + by)
    }
}

/// A picture, or letters where there is none.
struct Badge: View {
    let picture: UIImage?
    let letters: String
    let side: CGFloat

    var body: some View {
        ZStack {
            Color(.tertiarySystemFill)
            if let picture {
                Image(uiImage: picture).resizable()
            } else {
                Text(letters).font(.system(size: side * 0.38, weight: .semibold)).foregroundStyle(Color.accentColor)
            }
        }
        .frame(width: side, height: side)
        .clipShape(RoundedRectangle(cornerRadius: side / 6))
        .accessibilityHidden(true)
    }
}

/// The station sends the names of its songs.
struct Note: View {
    var body: some View {
        Image(systemName: "music.note").font(.footnote).foregroundStyle(Color.secondary).accessibilityLabel(t("sends_songs"))
    }
}

private struct NoticeLine: View {
    @EnvironmentObject private var library: Library

    var body: some View {
        if let notice = library.notice {
            Text(notice)
                .font(.footnote).multilineTextAlignment(.center).padding(12)
                .background(.thickMaterial, in: RoundedRectangle(cornerRadius: 12)).padding()
                .task(id: notice) {
                    UIAccessibility.post(notification: .announcement, argument: notice)
                    try? await Task.sleep(nanoseconds: 3_500_000_000)
                    if !Task.isCancelled { library.notice = nil }
                }
        }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// Name and address of a station, a new one or `old`.
struct StationForm: View {
    let old: Station?
    @EnvironmentObject private var library: Library
    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var url: String
    @State private var fault = ""

    init(old: Station?) {
        self.old = old
        _name = State(initialValue: old?.name ?? "")
        _url = State(initialValue: old?.url ?? "")
    }

    var body: some View {
        NavigationStack {
            Form {
                TextField(t("station_name"), text: $name)
                TextField(t("station_url"), text: $url)
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                if !fault.isEmpty { Text(fault).foregroundStyle(.red) }
            }
            .navigationTitle(t(old == nil ? "add_title" : "edit_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) { Button(t("save"), action: save) }
            }
        }
    }

    private func save() {
        guard let new = Stations.make(name: name, url: url) else { return fault = t("invalid") }
        if library.stations.contains(where: { $0 != old && $0.url == new.url }) { return fault = t("exists") }
        if let at = library.stations.firstIndex(where: { $0 == old }) { library.stations[at] = new } else { library.add(new) }
        dismiss()
    }
}
