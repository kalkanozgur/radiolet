package io.github.kalkanozgur.radiolet

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Metadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.ForwardingRenderer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.metadata.MetadataOutput
import androidx.media3.exoplayer.metadata.MetadataRenderer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.extractor.metadata.icy.IcyInfo
import androidx.media3.session.CommandButton
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSession.ConnectionResult
import androidx.media3.session.MediaSession.ControllerInfo
import androidx.media3.session.MediaSession.MediaItemsWithStartPosition
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionCommands
import androidx.media3.session.SessionResult
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import org.json.JSONException
import java.io.IOException
import java.util.Locale
import kotlin.concurrent.thread

private const val AFTER_END_MS = 1_000L
private const val AFTER_ERROR_MS = 5_000L
private const val STUCK_MS = 15_000L
private const val GIVE_UP_MS = 30 * 60_000L
private const val MINUTE_MS = 60_000L
private const val DISCOVER_MS = 15_000L

/** Stops the radio after [SLEEP_MINUTES], 0 turns that off; the session extras tell the time as [SLEEP_AT]. */
val SLEEP = SessionCommand("radiolet.sleep", Bundle.EMPTY)
const val SLEEP_MINUTES = "minutes"
const val SLEEP_AT = "sleep_at"

/** Adds the song heard to the favorites, or takes it out. */
val LIKE = SessionCommand("radiolet.like", Bundle.EMPTY)

/** Plays a search result, [PREVIEW_NAME] at [PREVIEW_URL], without adding it to the list. */
val PREVIEW = SessionCommand("radiolet.preview", Bundle.EMPTY)
const val PREVIEW_NAME = "name"
const val PREVIEW_URL = "url"

/** Plays a suggestion, or with [OR_NEXT] the next station when there is none; the answer may carry a [MESSAGE]. */
val DISCOVER = SessionCommand("radiolet.discover", Bundle.EMPTY)
const val OR_NEXT = "or_next"
const val MESSAGE = "message"

/** The station's name, the song and its genre and year travel in the metadata. */
const val FACTS = "facts"

/** Plays the stations; the screens, the notification, headsets and remotes all control it from outside. */
@OptIn(UnstableApi::class)
class RadioService : MediaSessionService() {
    private lateinit var player: ExoPlayer
    private lateinit var session: MediaSession
    private val handler = Handler(Looper.getMainLooper())
    private val reconnect = Runnable {
        player.stop()
        player.seekToDefaultPosition()
        player.prepare()
    }

    /** A server can keep the connection open and send nothing, which is neither an end nor an error. */
    private val stuck = Runnable { if (player.playWhenReady) reconnect.run() }

    /** Without it a night without network would keep the device awake until morning. */
    private val giveUp = Runnable { player.pause() }
    private var silent = false
    private val sleep = Runnable { player.pause() }
    private lateinit var wakeLock: PowerManager.WakeLock

    /** The song on air, as the station sends it. */
    /** Read by the thread that looks for its cover, too. */
    @Volatile
    private var song = ""

    /** Since when the station plays without a break; 0 when it does not. */
    private var playingSince = 0L

    /** The answer to whoever asked for a suggestion that is still being looked for. */
    private var discovery: SettableFuture<SessionResult>? = null

    /** Counts the minutes heard, for the suggestions. */
    private val minute = object : Runnable {
        override fun run() {
            MobileData.save(this@RadioService)
            val url = player.currentMediaItem?.mediaId
            if (url != null && player.isPlaying && player.volume > 0 && Settings.on(this@RadioService, Settings.LISTENING)) {
                Suggest.record(this@RadioService, url)
            }
            handler.postDelayed(this, MINUTE_MS)
        }
    }

    override fun attachBaseContext(base: Context) = super.attachBaseContext(Look.wrap(base))

    override fun onCreate() {
        super.onCreate()
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "radiolet:reconnect")
            .apply { setReferenceCounted(false) }
        val http = DefaultHttpDataSource.Factory()
            .setUserAgent(USER_AGENT)
            .setAllowCrossProtocolRedirects(true)
            .setTransferListener(MobileData.Counter(this))
        // A dropped connection is retried without end while the buffer keeps playing.
        val sources = DefaultMediaSourceFactory(this)
            .setDataSourceFactory(http)
            .setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(Int.MAX_VALUE))
        val audio = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()
        val leveler = Leveler { url, lufs, seconds ->
            handler.post {
                TestLog.add("loudness %.1f after $seconds s".format(Locale.ROOT, lufs))
                Levels.change(this, url) { it.copy(lufs = lufs, seconds = maxOf(seconds, it.seconds)) }
            }
        }
        player = ExoPlayer.Builder(this, Renderers(this, leveler))
            .setMediaSourceFactory(sources)
            .setLoadControl(Waiting(this))
            .setAudioAttributes(audio, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        player.addListener(Watcher())
        session = MediaSession.Builder(this, StationPlayer())
            .setCallback(Requests())
            .apply {
                // The card on a television's home screen may not start it from the background; without one it opens the app itself.
                if (!resources.getBoolean(R.bool.remote)) {
                    val open = Intent(this@RadioService, MainActivity::class.java)
                    setSessionActivity(PendingIntent.getActivity(this@RadioService, 0, open, PendingIntent.FLAG_IMMUTABLE))
                }
            }
            .build()
        handler.postDelayed(minute, MINUTE_MS)
        Control.serve(this, ::act)
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_antenna_3) },
        )
    }

    override fun onGetSession(controller: ControllerInfo) = session

    /** A press in the app's row on a television's home screen. Like everyone else, it can only play what is in the list. */
    @OptIn(UnstableApi::class)
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action
        if (action in PRESSES) {
            // Otherwise done when a controller connects; without it the radio would play without its notification.
            addSession(session)
            val now = player.currentMediaItem
            when (action) {
                PRESS_TOGGLE -> if (now == null) Stations.last(this)?.let(::tune) else Util.handlePlayPauseButtonAction(session.player)
                PRESS_NEXT -> session.player.seekToNext()
                PRESS_PREVIOUS -> session.player.seekToPrevious()
                PRESS_STATION -> Stations.load(this).find { it.url == intent?.dataString }?.let {
                    if (it.url != now?.mediaId || !player.playWhenReady) tune(it)
                }
            }
        }
        return super.onStartCommand(intent, flags, startId)
    }

    // Swiping the app out of the recent apps closes the radio, as the person means it to.
    override fun onTaskRemoved(rootIntent: Intent?) = pauseAllPlayersAndStopSelf()

    override fun onDestroy() {
        Control.serve(this, null)
        handler.removeCallbacksAndMessages(null)
        session.release()
        player.release()
        MobileData.save(this)
        super.onDestroy()
    }

    /** The heart on the notification and the lock screen, filled once the song is a favorite. */
    private fun offerLike() {
        if (song.isEmpty()) {
            session.setMediaButtonPreferences(ImmutableList.of())
            return
        }
        val on = History.isFavorite(this, song)
        val button = CommandButton.Builder(if (on) CommandButton.ICON_HEART_FILLED else CommandButton.ICON_HEART_UNFILLED)
            .setSessionCommand(LIKE)
            // The language may have been changed since the service started.
            .setDisplayName(Look.wrap(this).getString(if (on) R.string.unlike_song else R.string.like_song))
            .build()
        session.setMediaButtonPreferences(ImmutableList.of(button))
    }

    /** Puts the picture, genre and year on the song, if it is still the one on air. */
    private fun decorate(url: String, name: String, picture: ByteArray?, facts: String) {
        val item = player.currentMediaItem ?: return
        if (item.mediaId != url || song != name) return
        val metadata = item.mediaMetadata.buildUpon()
            .setArtworkData(picture, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
            .setExtras(Bundle().apply { putString(FACTS, facts) })
            .build()
        val named = item.buildUpon().setMediaMetadata(metadata).build()
        if (named != item) player.replaceMediaItem(player.currentMediaItemIndex, named)
    }

    /**
     * Puts the station's logo on the song, and its cover, year and genre once they are found: that can take
     * a while, so what was found is kept and there at once when the song is heard again.
     */
    private fun dress(url: String, name: String) {
        // Taken from the item, so that a station only being tried out gets its logo too.
        val station = Station(player.currentMediaItem?.mediaMetadata?.station?.toString() ?: return, url)
        val covers = Settings.on(this, Settings.COVERS) && " - " in name
        val wanted = { song == name }
        thread {
            val kept = if (covers) Covers.large(this, name) else null
            val known = if (covers) History.factsOf(this, name) else ""
            var picture = kept ?: stationLogo(this, station)
            fun show(facts: String) {
                val now = picture
                handler.post {
                    if (facts != known && Settings.on(this, Settings.SONG_HISTORY)) History.describe(this, name, facts)
                    decorate(url, name, now, facts)
                }
            }
            show(known)
            if (!covers || kept != null && known.isNotEmpty()) return@thread
            try {
                val track = findTrack(name, wanted = wanted) ?: return@thread
                val cover = kept ?: coverOf(track)
                TestLog.add(if (cover == null) "no cover" else "cover")
                if (cover != null && Settings.on(this, Settings.SONG_HISTORY)) Covers.keep(this, name, cover)
                picture = cover ?: picture
                if (known.isNotEmpty()) return@thread show(known)
                show(songFacts("", track.year))
                val genre = genreOf(track, wanted)
                if (genre.isNotEmpty()) show(songFacts(genre, track.year))
            } catch (_: IOException) {
                TestLog.add("no answer about the song")
            } catch (_: JSONException) {
            }
        }
    }

    /** Another choice was made meanwhile. */
    private fun cancelDiscovery() {
        val asked = discovery ?: return
        discovery = null
        asked.set(SessionResult(SessionResult.RESULT_SUCCESS))
    }

    /** Looks for a suggestion and plays it; [orNext] falls back on the list. */
    private fun discover(orNext: Boolean): ListenableFuture<SessionResult> {
        discovery?.let { return it }
        val asked = SettableFuture.create<SessionResult>()
        discovery = asked
        val url = player.currentMediaItem?.mediaId
        // Left after a few seconds: not what was wanted.
        val skipped = playingSince > 0 && SystemClock.elapsedRealtime() - playingSince in 3_000 until 20_000
        fun end(picks: Picks?) {
            if (discovery !== asked) return
            discovery = null
            TestLog.add("discover: ${picks?.found?.size ?: "no answer"}")
            val next = picks?.let { Suggest.next(this, it.found, url, skipped) }
            var message = 0
            if (next != null) {
                Suggest.learn(this, next.station.url, next.info)
                tune(next.station)
            } else if (!orNext || !walk(1)) {
                message = when {
                    picks == null -> R.string.search_failed
                    picks.found.isEmpty() -> R.string.nothing_yet
                    else -> R.string.no_other
                }
            }
            asked.set(SessionResult(SessionResult.RESULT_SUCCESS, Bundle().apply { putInt(MESSAGE, message) }))
        }
        handler.postDelayed({ end(null) }, DISCOVER_MS)
        val now = song
        val heard = Suggest.recent(this)
        thread {
            val picks = try {
                Suggest.picks(this, Locale.getDefault().country, now, url, heard)
            } catch (_: IOException) {
                null
            } catch (_: JSONException) {
                null
            }
            handler.post { end(picks) }
        }
        return asked
    }

    private fun tune(station: Station) {
        player.setMediaItem(mediaItem(station))
        player.prepare()
        player.play()
    }

    /** What another device of the user asks for, and what is played then. Only the list can be played. */
    private fun act(what: String, value: String): Playing {
        // As for the presses in the row of the home screen.
        addSession(session)
        val audio = getSystemService(AudioManager::class.java)
        val most = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val stations = Stations.load(this)
        when (what) {
            "play" -> if (!player.playWhenReady) {
                if (player.currentMediaItem == null) Stations.last(this)?.let(::tune) else Util.handlePlayButtonAction(session.player)
            }
            "stop" -> player.pause()
            "station" -> stations.find { Messages.hashOf(it.url) == value }?.let {
                if (it.url != player.currentMediaItem?.mediaId || !player.playWhenReady) tune(it)
            }
            "volume" -> value.toIntOrNull()?.takeIf { it in 0..100 }?.let {
                try {
                    audio.setStreamVolume(AudioManager.STREAM_MUSIC, (it * most + 50) / 100, AudioManager.FLAG_SHOW_UI)
                } catch (_: SecurityException) {
                    // Do not disturb keeps it silent.
                }
            }
        }
        val item = player.currentMediaItem
        return Playing(
            player.playWhenReady,
            if (audio.isVolumeFixed) null else audio.getStreamVolume(AudioManager.STREAM_MUSIC) * 100 / most,
            item?.let { Messages.hashOf(it.mediaId) }.orEmpty(),
            item?.mediaMetadata?.station?.toString().orEmpty(),
            song,
            stations.map { Messages.hashOf(it.url) to it.name },
        )
    }

    /** To the station before or after in the list; false when that is empty. */
    private fun walk(step: Int): Boolean {
        val groups = Stations.grouped(Stations.text(this))
        val url = player.currentMediaItem?.mediaId ?: Stations.last(this)?.url
        // Round inside the group of the station on.
        val stations = groups.find { group -> group.stations.any { it.url == url } }?.stations ?: groups.flatMap { it.stations }
        if (stations.isEmpty()) return false
        val now = stations.indexOfFirst { it.url == url }
        // From a station that is only being tried out, either way leads to the first one.
        tune(stations[if (now < 0) 0 else (now + step).mod(stations.size)])
        return true
    }

    private fun sleepIn(minutes: Int) {
        handler.removeCallbacks(sleep)
        val extras = Bundle()
        if (minutes > 0) {
            val delay = minutes * 60_000L
            handler.postDelayed(sleep, delay)
            extras.putLong(SLEEP_AT, System.currentTimeMillis() + delay)
        }
        session.sessionExtras = extras
    }

    private inner class Watcher : Player.Listener {
        /** The address of the station chosen last. */
        private var tuned = ""

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            // A paused live stream would go on from old audio, so pausing hangs up.
            if (!playWhenReady) {
                cancelDiscovery()
                handler.removeCallbacks(reconnect)
                player.stop()
                // Nobody looks for the reason when the next station is silent.
                player.volume = 1f
                showSong("")
                sleepIn(0)
            }
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            playingSince = if (isPlaying) SystemClock.elapsedRealtime() else 0
        }

        // A phone call or an assistant is over: go on live, not from the old audio in the buffer.
        override fun onPlaybackSuppressionReasonChanged(reason: Int) {
            if (reason == Player.PLAYBACK_SUPPRESSION_REASON_NONE) reconnectIn(0)
        }

        override fun onPlaybackStateChanged(state: Int) {
            TestLog.add("player ${STATES[state]}, wanted ${player.playWhenReady}")
            handler.removeCallbacks(stuck)
            if (state == Player.STATE_BUFFERING) handler.postDelayed(stuck, STUCK_MS)
            if (state == Player.STATE_ENDED) reconnectIn(AFTER_END_MS)
        }

        override fun onPlayerError(error: PlaybackException) {
            TestLog.add("player error ${error.errorCodeName}: ${error.cause}")
            reconnectIn(AFTER_ERROR_MS)
        }

        private fun reconnectIn(delay: Long) {
            handler.removeCallbacks(reconnect)
            if (!player.playWhenReady) return
            // The player lets the device sleep once a stream is over, and the reconnect would sleep with it.
            wakeLock.acquire(delay + 1_000)
            handler.postDelayed(reconnect, delay)
        }

        override fun onEvents(player: Player, events: Player.Events) {
            val now = player.playWhenReady && player.playbackState != Player.STATE_READY
            if (now == silent) return
            silent = now
            if (now) handler.postDelayed(giveUp, GIVE_UP_MS) else handler.removeCallbacks(giveUp)
        }

        override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
            handler.removeCallbacks(reconnect)
            handler.removeCallbacks(giveUp)
            silent = false
            if (item == null) return
            // Only a newly chosen station has no artist line; a new song of the same one has.
            if (item.mediaMetadata.artist == null) {
                TestLog.add("station ${item.mediaMetadata.station} ${item.mediaId}")
                if (item.mediaId != tuned) {
                    cancelDiscovery()
                    player.volume = 1f
                    Levels.play(this@RadioService, item.mediaId)
                }
                tuned = item.mediaId
                song = ""
                offerLike()
                dress(item.mediaId, "")
            }
            // A station only tried out from the search does not replace the last one.
            if (Stations.load(this@RadioService).any { it.url == item.mediaId }) {
                Stations.saveLast(this@RadioService, item.mediaId)
            }
            // The address was corrected after an error: the reconnect removed above was the only one on its way.
            val over = player.playbackState == Player.STATE_IDLE || player.playbackState == Player.STATE_ENDED
            if (player.playWhenReady && over) reconnect.run()
        }

        override fun onMetadata(metadata: Metadata) {
            for (i in 0 until metadata.length()) (metadata[i] as? IcyInfo)?.let { showSong(songTitle(it.rawMetadata)) }
        }

        private fun showSong(new: String) {
            val item = player.currentMediaItem ?: return
            // Between songs some stations send their own name; that is not a song.
            val own = item.mediaMetadata.station.toString()
            val name = History.clean(new).takeUnless { isStationName(it, own) }.orEmpty()
            if (name == song) return
            song = name
            TestLog.add("song $name")
            offerLike()
            val station = item.mediaMetadata.station.toString()
            val metadata = describe(station, name).buildUpon()
                .setArtworkData(item.mediaMetadata.artworkData, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                .build()
            player.replaceMediaItem(player.currentMediaItemIndex, item.buildUpon().setMediaMetadata(metadata).build())
            if (name.isEmpty()) return
            // A dash marks a song; a slogan alone proves nothing.
            if (" - " in name) Titles.mark(this@RadioService, item.mediaId)
            if (Settings.on(this@RadioService, Settings.SONG_HISTORY)) {
                History.add(this@RadioService, Heard(now(), History.clean(station), name))
            }
            if (Settings.on(this@RadioService, Settings.ARTISTS)) thread { Artists.hear(this@RadioService, name, own) }
            dress(item.mediaId, name)
        }
    }

    /** Next and previous walk through the station list, or next through the suggestions; the player itself only ever holds one station. */
    private inner class StationPlayer : ForwardingSimpleBasePlayer(player) {
        override fun getState(): State = super.getState().run {
            val commands = availableCommands.buildUpon().addAll(*NEXT, *PREVIOUS).build()
            buildUpon().setAvailableCommands(commands).build()
        }

        override fun handleSeek(index: Int, positionMs: Long, command: Int): ListenableFuture<*> {
            val step = when (command) {
                in NEXT -> 1
                in PREVIOUS -> -1
                else -> return super.handleSeek(index, positionMs, command)
            }
            if (step > 0 && Settings.smartNext(this@RadioService)) discover(true) else walk(step)
            return Futures.immediateVoidFuture()
        }
    }

    private inner class Requests : MediaSession.Callback {
        override fun onConnect(session: MediaSession, controller: ControllerInfo): ConnectionResult {
            val result = ConnectionResult.AcceptedResultBuilder(session, controller)
            if (controller.packageName == packageName) {
                result.setAvailableSessionCommands(SessionCommands.Builder().add(SLEEP).add(LIKE).add(PREVIEW).add(DISCOVER).build())
            }
            return result.build()
        }

        override fun onCustomCommand(
            session: MediaSession,
            controller: ControllerInfo,
            command: SessionCommand,
            args: Bundle,
        ): ListenableFuture<SessionResult> {
            if (command == SLEEP && player.playWhenReady) sleepIn(args.getInt(SLEEP_MINUTES))
            if (command == PREVIEW) {
                val name = args.getString(PREVIEW_NAME).orEmpty()
                Stations.fromInput(name, args.getString(PREVIEW_URL).orEmpty())?.let(::tune)
            }
            if (command == DISCOVER) return discover(args.getBoolean(OR_NEXT))
            val station = player.currentMediaItem?.mediaMetadata?.station
            if (command == LIKE && song.isNotEmpty() && station != null) {
                History.toggle(this@RadioService, Heard(now(), History.clean(station.toString()), song))
                offerLike()
            }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        // Other apps can connect too, so they only get to play what is in the list.
        override fun onAddMediaItems(
            session: MediaSession,
            controller: ControllerInfo,
            items: MutableList<MediaItem>,
        ): ListenableFuture<MutableList<MediaItem>> {
            val stations = Stations.load(this@RadioService)
            val known = items.mapNotNull { item -> stations.find { it.url == item.mediaId }?.let(::mediaItem) }
            return Futures.immediateFuture(known.toMutableList())
        }

        override fun onPlaybackResumption(
            session: MediaSession,
            controller: ControllerInfo,
            isForPlayback: Boolean,
        ): ListenableFuture<MediaItemsWithStartPosition> {
            val station = Stations.last(this@RadioService)
                ?: return Futures.immediateFailedFuture(UnsupportedOperationException("empty list"))
            return Futures.immediateFuture(
                MediaItemsWithStartPosition(listOf(mediaItem(station)), 0, C.TIME_UNSET),
            )
        }
    }

    private companion object {
        /** By the number Media3 gives them. */
        val STATES = listOf("", "idle", "buffering", "ready", "ended")

        val NEXT = intArrayOf(Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
        val PREVIOUS = intArrayOf(Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)

        fun mediaItem(station: Station): MediaItem = MediaItem.Builder()
            .setMediaId(station.url)
            .setUri(station.url)
            .setMediaMetadata(describe(station.name, ""))
            .build()

        /** The song with the station under it, or the station alone. */
        fun describe(station: String, song: String): MediaMetadata = MediaMetadata.Builder()
            .setStation(station)
            .setTitle(song.ifEmpty { station })
            .setArtist(station.takeIf { song.isNotEmpty() })
            .build()
    }
}

/**
 * The sound goes through the [leveler]. Media3 looks for song names every 10 ms, which keeps the whole
 * player awake; twice a second is plenty.
 */
@OptIn(UnstableApi::class)
private class Renderers(context: Context, private val leveler: Leveler) : DefaultRenderersFactory(context) {
    override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioOutputPlaybackParams: Boolean): AudioSink =
        DefaultAudioSink.Builder(context).setAudioProcessors(arrayOf(leveler)).build()

    override fun buildMetadataRenderers(
        context: Context,
        output: MetadataOutput,
        looper: Looper,
        extensionMode: Int,
        out: ArrayList<Renderer>,
    ) {
        out += object : ForwardingRenderer(MetadataRenderer(output, looper)) {
            override fun getDurationToProgressUs(positionUs: Long, elapsedRealtimeUs: Long) = 500_000L
        }
    }
}

/**
 * Begins once as much sound is ready as the settings say. A live stream never gets further ahead than
 * it was at the start, and Media3 alone begins with one second.
 */
@OptIn(UnstableApi::class)
private class Waiting(private val context: Context) : DefaultLoadControl() {
    override fun shouldStartPlayback(parameters: LoadControl.Parameters) =
        isEnough(parameters.bufferedDurationUs, Settings.BUFFERS[Settings.buffer(context)], parameters.targetLiveOffsetUs)
}
