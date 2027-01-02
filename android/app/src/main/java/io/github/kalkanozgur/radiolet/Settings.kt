package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.widget.Toast
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.concurrent.thread

/** Choices kept between starts. */
object Settings {
    /** The same services as the Windows app. */
    val SERVICES = listOf(
        "YouTube Music" to "https://music.youtube.com/search?q=",
        "YouTube" to "https://www.youtube.com/results?search_query=",
        "Spotify" to "https://open.spotify.com/search/",
        "Apple Music" to "https://music.apple.com/search?term=",
        "Bandcamp" to "https://bandcamp.com/search?q=",
        "Discogs" to "https://www.discogs.com/search/?q=",
        "Qobuz" to "https://www.qobuz.com/us-en/search/tracks/",
    )

    /** The order of the menu, as on Windows; what is stored are positions in [SERVICES]. */
    val MENU = listOf(2, 1, 0, 3, 4, 5, 6)

    private const val YOUTUBE = 1
    private const val SPOTIFY = 2

    /** Spotify, Apple Music, Qobuz: what no shop has is not worth looking up there. */
    private val SHOPS = setOf(SPOTIFY, 3, 6)

    /** A search waits for the catalogue's answer. */
    private var asking = false

    /** Tell about newer versions without being asked. */
    const val UPDATES = "update_check"

    /** Ask MusicBrainz for genre, year and cover of each song, and with iTunes for an artist searched with Enter. */
    const val COVERS = "covers"

    /** Keep the list of songs heard. */
    const val SONG_HISTORY = "song_history"

    /** Keep how long each station is heard, for the suggestions. */
    const val LISTENING = "listening"

    /** Ask MusicBrainz what the artists heard play, for the suggestions; starts off as on Windows. */
    const val ARTISTS = "artist_genres"

    /** Let the user's other devices on the network control this one; starts off. */
    const val REMOTE = "remote"

    /** The button of the other devices on the main screen; starts off, as most people have one device. */
    const val SHOW_DEVICES = "show_devices"

    /** Next goes on to a suggestion instead of the next station of the list. */
    const val SMART_NEXT = "smart_next"

    /** How much sound is ready before a station begins or goes on after a break, a place in [BUFFERS]. */
    const val BUFFER = "buffer"

    /** Turn loud stations down to the level of the others. */
    const val EVEN = "even_loudness"

    /** In ms, as on Windows. */
    val BUFFERS = listOf(500, 1000, 3000, 5000, 8000)

    /** What suggestions are chosen by, one of the numbers in [Taste]. */
    const val PRIORITY = "next_priority"

    /** The genres picked by hand, a bit for each of [Taste.STYLES]. */
    const val STYLES = "next_styles"
    const val BOOST_FAVORITES = "boost_favorites"
    const val REDUCE_REPEATS = "reduce_repeats"

    private fun state(context: Context) = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    /** Start the last station when the app is opened; starts off. */
    const val PLAY_ON_OPEN = "play_on_open"

    /** Off until the user turns them on. */
    internal val STARTS_OFF = setOf(PLAY_ON_OPEN, ARTISTS, SMART_NEXT, REMOTE, SHOW_DEVICES)

    fun on(context: Context, key: String) = state(context).getBoolean(
        key,
        when (key) {
            in STARTS_OFF -> false
            // Asked for on the search page; older versions kept it unasked, and there it stays on.
            LISTENING -> Suggest.hasLog(context)
            else -> true
        },
    )

    fun buffer(context: Context) = state(context).getInt(BUFFER, 2).coerceIn(BUFFERS.indices)

    fun smartNext(context: Context) = on(context, SMART_NEXT) && on(context, LISTENING)

    /** It has little to go by without the listening history. */
    fun setSmartNext(context: Context, on: Boolean) {
        if (on) set(context, LISTENING, true)
        set(context, SMART_NEXT, on)
    }

    fun set(context: Context, key: String, value: Boolean) = state(context).edit().putBoolean(key, value).apply()

    /** Whether the styles picked by hand choose the suggestions; that needs no record of the listening. */
    fun byHand(context: Context) = number(context, PRIORITY) == Taste.PREFERENCES && number(context, STYLES) != 0

    fun suggests(context: Context) = on(context, LISTENING) || byHand(context)

    fun number(context: Context, key: String) = state(context).getInt(key, 0)

    fun setNumber(context: Context, key: String, value: Int) = state(context).edit().putInt(key, value).apply()

    /** Who had other devices before the button had a switch keeps it; asked once. */
    fun keepDevicesButton(context: Context) {
        if (!state(context).contains(SHOW_DEVICES)) set(context, SHOW_DEVICES, Control.others(context).isNotEmpty())
    }

    private const val CLOSED = "closed_groups"

    /** The groups of the station list that are folded up, by their compared names. */
    fun closedGroups(context: Context): Set<String> = state(context).getStringSet(CLOSED, null).orEmpty()

    fun setClosedGroups(context: Context, groups: Set<String>) = state(context).edit().putStringSet(CLOSED, groups).apply()

    /** The stations never to suggest again. */
    fun unwanted(context: Context) = Stations.parse(state(context).getString("unwanted", "").orEmpty())

    fun setUnwanted(context: Context, stations: List<Station>) =
        state(context).edit().putString("unwanted", Stations.toText(stations)).apply()

    fun service(context: Context) = state(context).getInt("service", SPOTIFY).coerceIn(SERVICES.indices)

    fun setService(context: Context, service: Int) = state(context).edit().putInt("service", service).apply()

    /** The song's words without what stands in brackets, which search engines trip over. */
    fun searchWords(song: String): String {
        fun words(text: String) =
            text.split(Regex("\\s+")).filter { it !in setOf("", "-", "–") }.joinToString(" ")
        return words(song.replace(Regex("\\([^()]*\\)?|\\[[^\\[\\]]*]?"), " ")).ifEmpty { words(song) }
    }

    /** Looks a song up on the chosen service, or on YouTube when record shops do not know it. */
    fun searchSong(activity: Activity, song: String, service: Int = service(activity)) {
        val words = searchWords(song)
        if (service !in SHOPS) return openSearch(activity, service, words)
        if (asking) return
        asking = true
        val answer = FutureTask { isReleased(words) }
        thread(block = answer::run)
        thread {
            // Slow or failed: go by the person's choice.
            val known = try {
                answer.get(3, TimeUnit.SECONDS)
            } catch (_: ExecutionException) {
                true
            } catch (_: TimeoutException) {
                true
            }
            activity.runOnUiThread {
                asking = false
                if (!activity.isFinishing) openSearch(activity, if (known) service else YOUTUBE, words)
            }
        }
    }

    fun copy(context: Context, text: String, done: Int) {
        context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(null, text))
        // Newer versions show it themselves.
        if (Build.VERSION.SDK_INT < 33) Toast.makeText(context, done, Toast.LENGTH_SHORT).show()
    }

    private fun openSearch(context: Context, service: Int, words: String) {
        val encoded = Uri.encode(words)
        // Spotify's own address goes straight into the app, with the words filled in.
        if (service == SPOTIFY && open(context, "spotify:search:$encoded")) return
        openWeb(context, SERVICES[service].second + encoded)
    }

    fun openWeb(context: Context, address: String) {
        if (!open(context, address)) Toast.makeText(context, R.string.no_browser, Toast.LENGTH_LONG).show()
    }

    /** Past this app, which would open its own links. */
    fun openBrowser(context: Context, address: String) {
        val browser = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_BROWSER)
        val view = Intent(Intent.ACTION_VIEW, Uri.parse(address)).apply { selector = browser }
        if (!open(context, view)) Toast.makeText(context, R.string.no_browser, Toast.LENGTH_LONG).show()
    }

    private fun open(context: Context, address: String) = open(context, Intent(Intent.ACTION_VIEW, Uri.parse(address)))

    private fun open(context: Context, intent: Intent) = try {
        context.startActivity(intent)
        true
    } catch (_: ActivityNotFoundException) {
        false
    }
}
