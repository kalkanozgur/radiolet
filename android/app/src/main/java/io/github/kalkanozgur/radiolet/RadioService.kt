package io.github.kalkanozgur.radiolet

import android.app.PendingIntent
import android.content.Intent
import android.os.Handler
import android.os.Looper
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
import androidx.media3.exoplayer.ExoPlayer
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

    override fun onCreate() {
        super.onCreate()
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
        player = ExoPlayer.Builder(this)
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
        handler.removeCallbacks(reconnect)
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
            }
        }

        override fun onPlaybackStateChanged(state: Int) {
            if (state == Player.STATE_ENDED) reconnectIn(AFTER_END_MS)
        }

        override fun onPlayerError(error: PlaybackException) = reconnectIn(AFTER_ERROR_MS)

        private fun reconnectIn(delay: Long) {
            handler.removeCallbacks(reconnect)
            if (player.playWhenReady) handler.postDelayed(reconnect, delay)
        }

        override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
            handler.removeCallbacks(reconnect)
            if (item != null) Stations.saveLast(this@RadioService, item.mediaId)
        }

        override fun onMetadata(metadata: Metadata) {
            val item = player.currentMediaItem ?: return
            for (i in 0 until metadata.length()) {
                val icy = metadata[i] as? IcyInfo ?: continue
                val named = item.buildUpon()
                    .setMediaMetadata(describe(item.mediaMetadata.station.toString(), songTitle(icy.rawMetadata)))
                    .build()
                if (named != item) player.replaceMediaItem(player.currentMediaItemIndex, named)
            }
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
                val now = stations.indexOfFirst { it.url == player.currentMediaItem?.mediaId }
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
