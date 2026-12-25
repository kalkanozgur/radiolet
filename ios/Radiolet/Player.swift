import AVFoundation
import Combine
import MediaPlayer

/// Plays one station at a time; keeps the lock screen and the song name up to date.
final class Player: ObservableObject {
    @Published private(set) var current: Station?
    @Published private(set) var song = ""
    @Published private(set) var playing = false

    private let avPlayer = AVPlayer()
    private let icy = IcyReader()
    private var bag = Set<AnyCancellable>()
    private var wanted = false          // the user asked for sound and has not stopped it
    private var retry: DispatchWorkItem?
    private var lostSince: Date?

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
    }

    func play(_ station: Station) {
        guard let url = URL(string: station.url) else { return }
        current = station
        song = ""    // the previous station's song must not stay on screen
        lostSince = nil
        connect(url)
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

    private func stop() {
        wanted = false
        retry?.cancel()
        retry = nil
        lostSince = nil
        avPlayer.pause()
        statusChanged()
    }

    private func reconnect(after delay: Double) {
        guard wanted else { return }
        let since = lostSince ?? Date()
        lostSince = since
        if Date().timeIntervalSince(since) >= Self.giveUp { return stop() }
        retry?.cancel()
        let work = DispatchWorkItem { [weak self] in
            guard let self, self.wanted, let url = self.current.flatMap({ URL(string: $0.url) }) else { return }
            self.connect(url)
            self.reconnect(after: Self.afterStall)    // cancelled once sound is back
        }
        retry = work
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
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
            guard raw.flatMap(AVAudioSession.InterruptionType.init) == .ended else { return }
            player.reconnect(after: 0)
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
        } else if let current {
            play(current)
        }
    }

    /// Paused or interrupted (a call): stop the metadata connection too.
    private func statusChanged() {
        if avPlayer.timeControlStatus == .playing {
            retry?.cancel()
            retry = nil
            lostSince = nil
        }
        let paused = avPlayer.timeControlStatus == .paused
        // While a reconnect is on its way the button still says stop.
        playing = !paused || retry != nil
        if paused {
            icy.stop()
            song = ""
        }
        updateNowPlaying()
    }

    private func setSong(_ title: String) {
        if let current, !IcyText.isStationName(title, station: current.name) {
            song = title
        } else {
            song = ""
        }
        updateNowPlaying()
    }

    private func updateNowPlaying() {
        guard let current else {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            return
        }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = [
            MPMediaItemPropertyTitle: song.isEmpty ? current.name : song,
            MPMediaItemPropertyArtist: song.isEmpty ? "" : current.name,
            MPNowPlayingInfoPropertyIsLiveStream: true,
            MPNowPlayingInfoPropertyPlaybackRate: playing ? 1.0 : 0.0,
        ]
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
            DispatchQueue.main.async { self?.step(1) }
            return .success
        }
        center.previousTrackCommand.addTarget { [weak self] _ in
            DispatchQueue.main.async { self?.step(-1) }
            return .success
        }
    }

    /// Next and previous walk through the station list, as on Android.
    private func step(_ by: Int) {
        let stations = Stations.load()
        guard !stations.isEmpty else { return }
        let now = stations.firstIndex { $0.url == current?.url } ?? -1
        play(stations[((now + by) % stations.count + stations.count) % stations.count])
    }
}
