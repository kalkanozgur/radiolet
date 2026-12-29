import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    @EnvironmentObject private var library: Library
    @AppStorage(Settings.playOnOpen) private var playOnOpen = false
    @AppStorage(Settings.service) private var service = 0
    @AppStorage(Settings.covers) private var covers = true
    @AppStorage(Settings.songHistory) private var songHistory = true
    @AppStorage(Settings.listening) private var listening = false
    @AppStorage(Settings.artists) private var artists = false
    @AppStorage(Settings.smartNext) private var smartNext = false
    @AppStorage(Settings.priority) private var priority = 0
    @AppStorage(Settings.styles) private var styles = 0
    @AppStorage(Settings.boostFavorites) private var boostFavorites = true
    @AppStorage(Settings.reduceRepeats) private var reduceRepeats = true
    @State private var isPicking = false
    @State private var file: [Station]?

    var body: some View {
        Form {
            Section(t("general")) { Toggle(t("play_on_open"), isOn: $playOnOpen) }
            Section(t("station_list")) {
                Button(t("export_list"), action: export)
                Button(t("import_list")) { isPicking = true }
            }
            Section(t("songs")) {
                Picker(t("song_service"), selection: $service) {
                    ForEach(Settings.services.indices, id: \.self) { Text(Settings.services[$0].0).tag($0) }
                }
                noted("covers", "covers_note", $covers)
                Toggle(t("keep_songs"), isOn: $songHistory)
                Toggle(t("keep_listening"), isOn: $listening)
                noted("artists", "artists_note", $artists)
            }
            Section(t("discovery")) {
                noted("smart_next", "smart_next_note", $smartNext)
                Picker(t("next_priority"), selection: $priority) {
                    ForEach(Array(["by_smart", "by_artist", "by_style", "by_preferences"].enumerated()), id: \.offset) {
                        Text(t($0.element)).tag($0.offset)
                    }
                }
                NavigationLink(value: Page.styles) {
                    LabeledContent(t("styles"), value: styles == 0 ? t("no_styles") : StylesView.names(StylesView.picked(styles)))
                }
                Toggle(t("boost_favorites"), isOn: $boostFavorites)
                Toggle(t("reduce_repeats"), isOn: $reduceRepeats)
                if !library.unwanted.isEmpty {
                    NavigationLink(value: Page.unwanted) { LabeledContent(t("unwanted"), value: "\(library.unwanted.count)") }
                }
            }
            Section { NavigationLink(t("about"), value: Page.about) }
        }
        .navigationTitle(t("menu"))
        .navigationBarTitleDisplayMode(.inline)
        // Switching a history off also deletes it. The artists and Smart Next only serve the suggestions, so
        // neither is on without them.
        .onChange(of: songHistory) { if !$0 { library.clearSongs() } }
        .onChange(of: listening) {
            if $0 { return }
            library.forgetListening()
            artists = false
            smartNext = false
        }
        .onChange(of: artists) { if $0 { listening = true } else { library.forgetArtists() } }
        .onChange(of: smartNext) { if $0 { listening = true } }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: [.text], onCompletion: read)
        .alert(t("stations_in_file", file?.count ?? 0), isPresented: isThere($file), presenting: file) { found in
            Button(t("append_list")) { save((library.stations + found).unique(by: \.url)) }
            Button(t("replace_list"), role: .destructive) { save(found) }
            Button(t("cancel"), role: .cancel) {}
        }
    }

    private func noted(_ name: String, _ note: String, _ on: Binding<Bool>) -> some View {
        Toggle(isOn: on) {
            Text(t(name))
            Text(t(note)).font(.footnote).foregroundStyle(.secondary)
        }
    }

    /// The share sheet offers to keep it in Files.
    private func export() {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("stations.txt")
        do {
            try Data(Stations.text(library.stations).utf8).write(to: file)
            library.sharing = Sharing(items: [file])
        } catch {
            library.notice = t("file_failed")
        }
    }

    /// One that is too large for a station list is refused, and what is not UTF-8 is no list.
    private func read(_ picked: Result<URL, Error>) {
        guard case .success(let url) = picked else { return }
        let isOpen = url.startAccessingSecurityScopedResource()
        defer { if isOpen { url.stopAccessingSecurityScopedResource() } }
        guard let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= 1_000_000,
              let data = try? Data(contentsOf: url), let text = String(data: data, encoding: .utf8) else {
            library.notice = t("file_failed")
            return
        }
        let found = Stations.parse(text)
        if found.isEmpty { library.notice = t("no_result") } else { file = found }
    }

    private func save(_ stations: [Station]) {
        library.stations = stations
        library.notice = t("list_changed")
    }
}

/// The styles picked by hand; suggestions follow them, and without any what was heard.
struct StylesView: View {
    @AppStorage(Settings.styles) private var styles = 0

    static func names(_ styles: [String]) -> String { styles.map { t("style.\($0)") }.joined(separator: ", ") }

    static func picked(_ styles: Int) -> [String] {
        Taste.styles.enumerated().filter { styles >> $0.offset & 1 == 1 }.map(\.element)
    }

    var body: some View {
        let picked = Self.picked(styles)
        List {
            Section(t("most_styles", Taste.mostStyles)) {
                ForEach(Taste.styles.sorted { t("style.\($0)").localizedCompare(t("style.\($1)")) == .orderedAscending }, id: \.self) { style in
                    let isOn = picked.contains(style)
                    Button { Settings.choose(isOn ? picked.filter { $0 != style } : picked + [style]) } label: {
                        HStack {
                            Text(t("style.\(style)")).foregroundStyle(Color.primary)
                            Spacer()
                            if isOn { Image(systemName: "checkmark").accessibilityHidden(true) }
                        }
                    }
                    .disabled(!isOn && picked.count >= Taste.mostStyles)
                    .accessibilityAddTraits(isOn ? .isSelected : [])
                }
            }
        }
        .navigationTitle(t("styles"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// A station taken away here may be suggested again.
struct UnwantedView: View {
    @EnvironmentObject private var library: Library

    var body: some View {
        List {
            ForEach(library.unwanted) { station in
                HStack {
                    Text(station.name)
                    Spacer()
                    Button(t("delete"), role: .destructive) { library.unwanted.removeAll { $0 == station } }
                }
            }
        }
        .navigationTitle(t("unwanted"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// What the app is, and where it comes from.
struct AboutView: View {
    @EnvironmentObject private var library: Library
    private static let source = "https://github.com/kalkanozgur/radiolet"
    private let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""

    var body: some View {
        List {
            Text(t("version", version))
            NavigationLink(t("guide"), value: Page.guide)
            Button(t("share_app")) { library.sharing = Sharing(items: [Share.page]) }
            link(t("feedback"), Share.feedbackLink(version: version, device: device))
            link("\(t("licence")): MIT", Self.source + "/blob/main/LICENSE")
            link("\(t("source")): GitHub", Self.source)
            link("\(t("station_data")): radio-browser.info", "https://www.radio-browser.info")
        }
        .navigationTitle(t("about"))
        .navigationBarTitleDisplayMode(.inline)
    }

    /// Like "iPhone15,2".
    private var device: String {
        var system = utsname()
        uname(&system)
        return withUnsafeBytes(of: &system.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }

    private func link(_ name: String, _ address: String) -> some View {
        Link(name, destination: URL(string: address)!)
    }
}

/// How the app is used; it opens by itself once for each edition.
struct GuideView: View {
    /// One more whenever the texts tell about a new version.
    static let edition = 1
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        List {
            ForEach(0..<7) { Text(LocalizedStringKey(t("guide_how.\($0)"))) }
            Button(t("guide_done")) { dismiss() }
        }
        .navigationTitle(t("guide"))
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { Settings.store.set(Self.edition, forKey: Settings.guideSeen) }
    }
}
