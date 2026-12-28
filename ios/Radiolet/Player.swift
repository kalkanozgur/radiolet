import AVFoundation
import Combine
import MediaPlayer
import UIKit

/// Plays one station at a time; keeps the lock screen, the song and its cover up to date. Main thread only.
final class Player: ObservableObject {
    /// `lost` is a station that does not answer, `waiting` a call or another app that has the sound.
    enum State { case stopped, connecting, lost, waiting, playing }

    @Published private(set) var current: Station?
    @Published private(set) var song = ""
    /// Genre and year of the song.
    @Published private(set) var facts = ""
    /// The song's cover, or else the station's logo.
    @Published private(set) var picture: UIImage?
    @Published private(set) var state = State.stopped
    @Published private(set) var sleepAt: Date?
    @Published private(set) var discovering = false

    /// The person wants sound, whether or not there is any yet.
    var playing: Bool { state != .stopped }

    private let library = Library.shared
    private let avPlayer = AVPlayer()
    private let icy = IcyReader()
    private var bag = Set<AnyCancellable>()
    private var wanted = false          // the user asked for sound and has not stopped it
    private var retry: DispatchWorkItem?
    private var lostSince: Date?
    private var interrupted = false     // a call or another app has the audio
    private var background = UIBackgroundTaskIdentifier.invalid
    private var retried = false         // the first try got no sound
    private var playingSince: Date?
    private var dressing: Task<Void, Never>?
    private var discovery: Task<Void, Never>?
    private var sleep: DispatchWorkItem?
    private var minutes: Timer?
    private var recent = [Recent]()     // the stations discovered in this run, the latest first
    private var discovered = 0

    // The same waits as on Android.
    private static let afterEnd = 1.0
    private static let afterError = 5.0
    private static let afterStall = 12.0
    private static let giveUp = 30.0 * 60

    init() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
        icy.onTitle = { [weak self] block in
            let title = IcyText.songTitle(block)
            DispatchQueue.main.async { self?.setSong(title) }
        }
        avPlayer.publisher(for: \.timeControlStatus)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.statusChanged() }
            .store(in: &bag)
        configureRemoteCommands()
        watchForLosses()
        minutes = Timer.scheduledTimer(withTimeInterval: 60, repeats: true) { [weak self] _ in
            if let self, self.state == .playing, let station = self.current { self.library.listened(to: station) }
        }
    }

    func play(_ station: Station) {
        guard let url = URL(string: station.url) else { return }
        cancelDiscovery()
        library.remember(station)
        if current?.url != station.url { picture = nil }
        current = station
        song = ""    // the previous station's song must not stay on screen
        dress()
        lostSince = nil
        playingSince = nil
        interrupted = false
        retried = false
        connect(url)
        reconnect(after: Self.afterStall)    // a connect that hangs says nothing
    }

    /** Always a new item: a live stream does not go on from old audio. */
    private func connect(_ url: URL) {
        retry?.cancel()
        retry = nil
        wanted = true
        try? AVAudioSession.sharedInstance().setActive(true)
        avPlayer.replaceCurrentItem(with: AVPlayerItem(url: url))
        avPlayer.play()
        icy.start(url)
        updateNowPlaying()
    }

    func stop() {
        cancelDiscovery()
        sleep(minutes: 0)
        wanted = false
        interrupted = false
        retry?.cancel()
        retry = nil
        lostSince = nil
        endBackgroundTask()
        avPlayer.pause()
        statusChanged()
    }

    private func reconnect(after delay: Double) {
        guard wanted, !interrupted, avPlayer.timeControlStatus != .playing else { return }
        let since = lostSince ?? Date()
        lostSince = since
        if Date().timeIntervalSince(since) >= Self.giveUp { return stop() }
        retry?.cancel()
        let work = DispatchWorkItem { [weak self] in
            guard let self, self.wanted, let url = self.current.flatMap({ URL(string: $0.url) }) else { return }
            self.retried = true
            self.connect(url)
            self.reconnect(after: Self.afterStall)    // cancelled once sound is back
        }
        retry = work
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        beginBackgroundTask()
        statusChanged()
    }

    // Without sound iOS soon suspends the app, and the retry with it. This buys a short while;
    // a longer outage is retried once the app is opened again.
    private func beginBackgroundTask() {
        guard background == .invalid else { return }
        background = UIApplication.shared.beginBackgroundTask { [weak self] in self?.endBackgroundTask() }
    }

    private func endBackgroundTask() {
        guard background != .invalid else { return }
        UIApplication.shared.endBackgroundTask(background)
        background = .invalid
    }

    private func watchForLosses() {
        let center = NotificationCenter.default
        func watch(_ name: Notification.Name, _ then: @escaping (Player, Notification) -> Void) {
            center.publisher(for: name)
                .receive(on: DispatchQueue.main)
                .sink { [weak self] note in if let self { then(self, note) } }
                .store(in: &bag)
        }
        func ours(_ player: Player, _ note: Notification) -> Bool {
            note.object as? AVPlayerItem === player.avPlayer.currentItem
        }
        watch(.AVPlayerItemDidPlayToEndTime) { if ours($0, $1) { $0.reconnect(after: Self.afterEnd) } }
        watch(.AVPlayerItemFailedToPlayToEndTime) { if ours($0, $1) { $0.reconnect(after: Self.afterError) } }
        watch(.AVPlayerItemPlaybackStalled) { if ours($0, $1) { $0.reconnect(after: Self.afterStall) } }
        // A call or an assistant is over: go on live.
        watch(AVAudioSession.interruptionNotification) { player, note in
            let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            switch raw.flatMap(AVAudioSession.InterruptionType.init) {
            case .began:
                player.interrupted = true
                player.retry?.cancel()
                player.retry = nil
                player.lostSince = nil
                player.statusChanged()
            case .ended:
                player.interrupted = false
                let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
                if AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume) {
                    player.reconnect(after: 0)
                } else {
                    player.stop()
                }
            default:
                break
            }
        }
        // Headphones pulled out: stay quiet.
        watch(AVAudioSession.routeChangeNotification) { player, note in
            let raw = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt
            if raw.flatMap(AVAudioSession.RouteChangeReason.init) == .oldDeviceUnavailable { player.stop() }
        }
        avPlayer.publisher(for: \.currentItem)
            .compactMap { $0 }
            .map { $0.publisher(for: \.status) }
            .switchToLatest()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] status in
                if status == .failed { self?.reconnect(after: Self.afterError) }
            }
            .store(in: &bag)
    }

    func toggle() {
        if playing {
            stop()
        } else if let station = current ?? library.last {
            play(station)
        }
    }

    /// Paused or interrupted (a call): stop the metadata connection too.
    private func statusChanged() {
        if avPlayer.timeControlStatus == .playing {
            retry?.cancel()
            retry = nil
            lostSince = nil
            retried = false
            endBackgroundTask()
        }
        let paused = avPlayer.timeControlStatus == .paused
        if avPlayer.timeControlStatus == .playing {
            state = .playing
            playingSince = playingSince ?? Date()
        } else {
            playingSince = nil
            // While a reconnect is on its way the button still says stop.
            state = interrupted ? .waiting : paused && retry == nil ? .stopped : retried ? .lost : .connecting
        }
        if paused {
            icy.stop()
            if !song.isEmpty {
                song = ""
                dress()
            }
        }
        updateNowPlaying()
    }

    private func setSong(_ title: String) {
        guard let current else { return }
        let title = title.withoutControls
        // Between songs some stations send their own name; that is not a song.
        let new = IcyText.isStationName(title, station: current.name) ? "" : title
        if new == song { return }
        song = new
        if !new.isEmpty { library.heard(new, on: current) }
        dress()
        updateNowPlaying()
    }

    /// Puts the station's logo on the song, and its cover, year and genre once they are found: that can take a
    /// while, so what was found is kept and there at once when the song is heard again.
    private func dress() {
        dressing?.cancel()
        guard let station = current else { return }
        let song = song
        let asks = Settings.on(Settings.covers) && song.contains(" - ")
        let kept = asks ? Covers.image(song) : nil
        let known = asks ? library.facts(of: song) : ""
        facts = known
        dressing = Task { @MainActor [weak self] in
            func show(_ picture: UIImage?) {
                if Task.isCancelled { return }
                self?.picture = picture
                self?.updateNowPlaying()
            }
            func tell(_ facts: String) {
                if Task.isCancelled { return }
                self?.facts = facts
                self?.library.describe(song, facts)
            }
            if let kept { show(kept) } else { show(await Logos.image(station)) }
            guard asks, kept == nil || known.isEmpty, let track = try? await Songs.find(song), !Task.isCancelled else { return }
            if kept == nil, let cover = await Covers.find(song, track, keep: Settings.on(Settings.songHistory)) { show(cover) }
            if !known.isEmpty { return }
            tell(Songs.facts(genre: "", date: track.year))
            if let genre = try? await Songs.genre(of: track), !genre.isEmpty { tell(Songs.facts(genre: genre, date: track.year)) }
        }
    }

    private func updateNowPlaying() {
        guard let current else {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            return
        }
        var now: [String: Any] = [
            MPMediaItemPropertyTitle: song.isEmpty ? current.name : song,
            MPMediaItemPropertyArtist: song.isEmpty ? "" : current.name,
            MPNowPlayingInfoPropertyIsLiveStream: true,
            MPNowPlayingInfoPropertyPlaybackRate: playing ? 1.0 : 0.0,
        ]
        if let picture { now[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: picture.size) { _ in picture } }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = now
    }

    /// Stops the radio after so many minutes; 0 turns that off.
    func sleep(minutes: Int) {
        sleep?.cancel()
        sleep = nil
        sleepAt = nil
        guard minutes > 0 else { return }
        let work = DispatchWorkItem { [weak self] in self?.stop() }
        sleep = work
        sleepAt = Date().addingTimeInterval(Double(minutes) * 60)
        DispatchQueue.main.asyncAfter(deadline: .now() + Double(minutes) * 60, execute: work)
    }

    /// On to a suggestion when the settings say so, or else to the next station of the list.
    func next() {
        if Settings.on(Settings.smartNext), Settings.on(Settings.listening) { discover(orNext: true) } else { step(1) }
    }

    func previous() { step(-1) }

    /// The addresses not to put first again.
    var justHeard: [String] { Settings.on(Settings.reduceRepeats) ? recent.prefix(3).map(\.url) : [] }

    /// Looks for a suggestion and plays it; `orNext` falls back on the list.
    func discover(orNext: Bool = false) {
        if discovering { return }
        discovering = true
        let (mind, song, url, heard) = (library.mind, song, current?.url, justHeard)
        // Left after a few seconds: not what was wanted.
        let skipped = playingSince.map { (3..<20).contains(Date().timeIntervalSince($0)) } ?? false
        discovery = Task { @MainActor [weak self] in
            let asked = { try await Suggestions.shared.picks(mind, song: song, url: url, heard: heard) }
            let picks = try? await together([asked], most: 15)[0].get()
            guard let self, !Task.isCancelled else { return }
            self.discovering = false
            self.library.learn(picks?.learned ?? [:])
            if let found = picks?.found, let next = self.pick(found, after: url, skipped: skipped) {
                self.library.learn([next.id: next.info])
                self.play(next.station)
            } else if !orNext || !self.step(1) {
                self.library.notice = t(picks == nil ? "search_failed" : picks!.found.isEmpty ? "nothing_yet" : "no_other")
            }
        }
    }

    private func pick(_ found: [Found], after url: String?, skipped: Bool) -> Found? {
        let known = Settings.on(Settings.reduceRepeats) ? recent : recent.filter(\.skipped)
        // Every fifth discovery looks for another genre.
        guard let next = Taste.next(found, after: url, known, explore: (discovered + 1) % 5 == 0) else { return nil }
        if skipped, recent.first?.url == url { recent[0].skipped = true }
        recent = Array(([Recent(url: next.id, tags: next.info.tags)] + recent).prefix(8))
        discovered += 1
        return next
    }

    /// Another choice was made meanwhile.
    private func cancelDiscovery() {
        discovery?.cancel()
        discovery = nil
        discovering = false
    }

    private func configureRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()
        center.playCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async {
                if let self, !self.playing { self.toggle() }
            }
            return .success
        }
        center.pauseCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async { self?.stop() }
            return .success
        }
        center.togglePlayPauseCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async { self?.toggle() }
            return .success
        }
        center.nextTrackCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async { self?.next() }
            return .success
        }
        center.previousTrackCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async { self?.previous() }
            return .success
        }
    }

    /// To the station before or after in the list, false when that is empty. From one that is only being tried
    /// out, either way leads to the first one.
    @discardableResult
    private func step(_ by: Int) -> Bool {
        let stations = library.stations
        guard let first = stations.first else { return false }
        let now = stations.firstIndex { $0.url == (current ?? library.last)?.url }
        play(now.map { stations[($0 + by + stations.count) % stations.count] } ?? first)
        return true
    }
}
