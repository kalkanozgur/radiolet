package io.github.kalkanozgur.radiolet

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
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
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.ForwardingRenderer
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.metadata.MetadataOutput
import androidx.media3.exoplayer.metadata.MetadataRenderer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.extractor.metadata.icy.IcyInfo
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSession.ControllerInfo
import androidx.media3.session.MediaSession.MediaItemsWithStartPosition
import androidx.media3.session.MediaSessionService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture

private const val AFTER_END_MS = 1_000L
private const val AFTER_ERROR_MS = 5_000L
private const val GIVE_UP_MS = 30 * 60_000L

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

    /** Without it a night without network would keep the device awake until morning. */
    private val giveUp = Runnable { player.pause() }
    private var silent = false
    private lateinit var wakeLock: PowerManager.WakeLock

    override fun onCreate() {
        super.onCreate()
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "radiolet:reconnect")
            .apply { setReferenceCounted(false) }
        val http = DefaultHttpDataSource.Factory()
            .setUserAgent(USER_AGENT)
            .setAllowCrossProtocolRedirects(true)
        // A dropped connection is retried without end while the buffer keeps playing.
        val sources = DefaultMediaSourceFactory(this)
            .setDataSourceFactory(http)
            .setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(Int.MAX_VALUE))
        val audio = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()
        player = ExoPlayer.Builder(this, Renderers(this))
            .setMediaSourceFactory(sources)
            .setAudioAttributes(audio, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        player.addListener(Watcher())
        val open = Intent(this, MainActivity::class.java)
        session = MediaSession.Builder(this, StationPlayer())
            .setCallback(Requests())
            .setSessionActivity(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
            .build()
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_radio) },
        )
    }

    override fun onGetSession(controller: ControllerInfo) = session

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        session.release()
        player.release()
        super.onDestroy()
    }

    private inner class Watcher : Player.Listener {
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            // A paused live stream would go on from old audio, so pausing hangs up.
            if (!playWhenReady) {
                handler.removeCallbacks(reconnect)
                player.stop()
                showSong("")
            }
        }

        // A phone call or an assistant is over: go on live, not from the old audio in the buffer.
        override fun onPlaybackSuppressionReasonChanged(reason: Int) {
            if (reason == Player.PLAYBACK_SUPPRESSION_REASON_NONE && player.playWhenReady) reconnect.run()
        }

        override fun onPlaybackStateChanged(state: Int) {
            if (state == Player.STATE_ENDED) reconnectIn(AFTER_END_MS)
        }

        override fun onPlayerError(error: PlaybackException) = reconnectIn(AFTER_ERROR_MS)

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
            handler.removeCallbacksAndMessages(null)
            silent = false
            if (item != null) Stations.saveLast(this@RadioService, item.mediaId)
        }

        override fun onMetadata(metadata: Metadata) {
            for (i in 0 until metadata.length()) (metadata[i] as? IcyInfo)?.let { showSong(songTitle(it.rawMetadata)) }
        }

        private fun showSong(song: String) {
            val item = player.currentMediaItem ?: return
            val named = item.buildUpon()
                .setMediaMetadata(describe(item.mediaMetadata.station.toString(), song))
                .build()
            if (named != item) player.replaceMediaItem(player.currentMediaItemIndex, named)
        }
    }

    /** Next and previous walk through the station list; the player itself only ever holds one station. */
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
            val stations = Stations.load(this@RadioService)
            if (stations.isNotEmpty()) {
                val url = player.currentMediaItem?.mediaId ?: Stations.last(this@RadioService)?.url
                val now = stations.indexOfFirst { it.url == url }
                this@RadioService.player.run {
                    setMediaItem(mediaItem(stations[(now + step).mod(stations.size)]))
                    prepare()
                    play()
                }
            }
            return Futures.immediateVoidFuture()
        }
    }

    private inner class Requests : MediaSession.Callback {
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

/** Media3 looks for song names every 10 ms, which keeps the whole player awake; twice a second is plenty. */
@OptIn(UnstableApi::class)
private class Renderers(context: Context) : DefaultRenderersFactory(context) {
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
