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
    }

    func play(_ station: Station) {
        guard let url = URL(string: station.url) else { return }
        current = station
        song = ""    // the previous station's song must not stay on screen
        try? AVAudioSession.sharedInstance().setActive(true)
        avPlayer.replaceCurrentItem(with: AVPlayerItem(url: url))
        avPlayer.play()
        icy.start(url)
        updateNowPlaying()
    }

    func toggle() {
        if playing {
            avPlayer.pause()
        } else if let current {
            play(current)
        }
    }

    /// Paused or interrupted (a call): stop the metadata connection too.
    private func statusChanged() {
        let paused = avPlayer.timeControlStatus == .paused
        playing = !paused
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
            DispatchQueue.main.async { self?.avPlayer.pause() }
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
