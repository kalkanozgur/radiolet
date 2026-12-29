import SwiftUI

/// Finds stations: a tap listens to one, the plus puts it in the list; the page stays open for both.
struct SearchView: View {
    @EnvironmentObject private var player: Player
    @EnvironmentObject private var library: Library
    @State var words: String
    /// The words Enter was pressed on; they are looked for as a genre and an artist too.
    @State private var submitted = ""
    /// With an empty box: the popular stations instead of the suggested ones.
    @State private var popular = false
    /// For typed words: only stations of this country.
    @State private var homeOnly = false
    @State private var found = [Found]()
    @State private var line = ""
    @State private var isOld = false
    @State private var isAdding = false
    @AppStorage(Settings.listening) private var listening = false
    @AppStorage(Settings.styles) private var styles = 0
    @AppStorage(Settings.priority) private var priority = 0

    /// What is asked; another one replaces it and its answer.
    private struct Question: Hashable {
        let words: String
        let isBroad, popular, homeOnly, listening: Bool
        let styles, priority: Int
    }

    private var question: Question {
        let words = words.trimmed
        return Question(
            words: words, isBroad: !words.isEmpty && submitted == words, popular: popular, homeOnly: homeOnly,
            listening: listening, styles: styles, priority: priority
        )
    }

    /// Suggestions are allowed where they would show.
    private var isOff: Bool { question.words.isEmpty && !popular && !Settings.suggests }

    var body: some View {
        let isEmpty = question.words.isEmpty
        let home = Locale.current.localizedString(forRegionCode: library.country) ?? ""
        List {
            Section {
                TextField(t("search_hint"), text: $words)
                    .submitLabel(.search).autocorrectionDisabled().textInputAutocapitalization(.never)
                    .onSubmit { submitted = question.words }
                Picker(t("search_title"), selection: isEmpty ? $popular : $homeOnly) {
                    Text(t(isEmpty ? "suggested" : "all_songs")).tag(false)
                    Text(isEmpty ? (home.isEmpty ? t("popular") : t("popular_in", home)) : home).tag(true)
                }
                .pickerStyle(.segmented)
                if isEmpty, !popular {
                    NavigationLink(value: Page.styles) {
                        Text(Settings.taste.byHand ? t("loved_styles", StylesView.names(Settings.taste.chosen)) : t("choose_styles"))
                    }
                }
                if isOff { Button(t("allow_suggestions")) { listening = true } }
                Text(line).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("line")
            }
            Section {
                ForEach(found) { row($0) }
                // Whoever finds nothing may know the address.
                if isEmpty || found.isEmpty { Button(t("by_address")) { isAdding = true } }
            }
            .opacity(isOld ? 0.4 : 1)
        }
        .navigationTitle(t("search_title"))
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $isAdding) { StationForm(old: nil) }
        // Another tab's rows would look like this one's.
        .onChange(of: popular) { _ in found = [] }
        .onChange(of: homeOnly) { _ in found = [] }
        .task(id: question) { await ask(question) }
    }

    private func row(_ item: Found) -> some View {
        let isOn = player.playing && player.current?.url == item.id
        let isMine = library.isListed(item.station)
        return HStack {
            Button { listen(item, isOn) } label: {
                HStack(spacing: 12) {
                    Badge(picture: nil, letters: item.info.country.isEmpty ? String(item.station.name.prefix(1)) : item.info.country, side: 36)
                    VStack(alignment: .leading) {
                        Text(item.station.name).fontWeight(isOn ? .bold : .regular).foregroundStyle(isOn ? Color.accentColor : .primary)
                        Text([isOn ? t("playing") : "", item.detail, isMine ? t("in_list") : ""].filter { !$0.isEmpty }.joined(separator: " · "))
                            .font(.footnote).foregroundStyle(Color.secondary)
                    }
                    Spacer(minLength: 0)
                    if library.singing.contains(item.id) { Note() }
                }
                .multilineTextAlignment(.leading)
                .contentShape(Rectangle())
            }
            Button { add(item) } label: { Image(systemName: isMine ? "checkmark" : "plus").frame(width: 44, height: 44) }
                .accessibilityLabel(t(isMine ? "listed" : "add_found", item.station.name))
        }
        .buttonStyle(.borderless)
    }

    private func listen(_ item: Found, _ isOn: Bool) {
        if isOn { return }
        // Kept, so that its country and genres are known if it is added later.
        library.learn([item.id: item.info])
        player.play(item.station)
    }

    private func add(_ item: Found) {
        library.add(item.station)
        library.learn([item.id: item.info])
        // What is on already goes on; from now on it is a station of the list.
        if player.current?.url == item.id { library.remember(item.station) }
        library.notice = t("listed", item.station.name)
    }

    private func ask(_ question: Question) async {
        let words = question.words
        if words.count == 1 { return }
        if isOff {
            found = []
            line = t("suggestions_off")
            return
        }
        // The typing may go on.
        if !words.isEmpty, !question.isBroad { try? await Task.sleep(nanoseconds: 400_000_000) }
        if Task.isCancelled { return }
        line = t("searching")
        // An answer that is quick shows no sign of waiting, which would only flicker.
        let signs = Task { @MainActor in
            try await Task.sleep(nanoseconds: 300_000_000)
            isOld = true
            try await Task.sleep(nanoseconds: 2_700_000_000)
            line = t("slow")
        }
        let (mind, song, url, heard, country) = (library.mind, player.song, player.current?.url, player.justHeard, library.country)
        let known = library.songs + library.favorites
        let search = { () async throws -> Picks in
            if words.isEmpty, !question.popular {
                return try await Suggestions.shared.picks(mind, song: song, url: url, heard: heard)
            }
            let found: [Found]
            if words.isEmpty {
                found = try await Directory.popular(country)
            } else if question.isBroad {
                found = try await Explore.search(words, question.homeOnly ? country : "", heard: known, ask: Settings.on(Settings.covers))
            } else {
                found = try await Directory.named(words, question.homeOnly ? country : "")
            }
            return Picks(found: found, liked: "", fromList: false, learned: [:])
        }
        let answer = await together([search], most: 15)[0]
        signs.cancel()
        if Task.isCancelled { return }
        isOld = false
        guard case .success(let picks) = answer else {
            found = []
            line = t("search_failed")
            return
        }
        found = picks.found
        library.learn(picks.learned)
        if !words.isEmpty {
            line = found.isEmpty ? t("no_result") : t("found", found.count)
        } else if question.popular {
            line = t(found.isEmpty ? "no_result" : "most_played")
        } else {
            line = found.isEmpty ? t("nothing_yet") : Settings.taste.byHand ? t("by_styles")
                : t(picks.fromList ? "by_list" : "by_history", picks.liked)
        }
    }
}
