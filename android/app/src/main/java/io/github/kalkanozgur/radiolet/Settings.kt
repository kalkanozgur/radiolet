package io.github.kalkanozgur.radiolet

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast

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

    private const val SPOTIFY = 2

    /** Ask Deezer for cover, genre and year of each song. */
    const val COVERS = "covers"

    /** Keep the list of songs heard. */
    const val SONG_HISTORY = "song_history"

    /** Keep how long each station is heard, for the suggestions. */
    const val LISTENING = "listening"

    private fun state(context: Context) = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    /** Start the last station when the app is opened; the one choice that starts off. */
    const val PLAY_ON_OPEN = "play_on_open"

    fun on(context: Context, key: String) = state(context).getBoolean(key, key != PLAY_ON_OPEN)

    fun set(context: Context, key: String, value: Boolean) = state(context).edit().putBoolean(key, value).apply()

    fun service(context: Context) = state(context).getInt("service", SPOTIFY).coerceIn(SERVICES.indices)

    fun setService(context: Context, service: Int) = state(context).edit().putInt("service", service).apply()

    /** The song's words without what stands in brackets, which search engines trip over. */
    fun searchWords(song: String): String {
        fun words(text: String) =
            text.split(Regex("\\s+")).filter { it !in setOf("", "-", "–") }.joinToString(" ")
        return words(song.replace(Regex("\\([^()]*\\)?|\\[[^\\[\\]]*]?"), " ")).ifEmpty { words(song) }
    }

    fun searchSong(context: Context, song: String, service: Int = service(context)) {
        val words = Uri.encode(searchWords(song))
        fun open(address: String) = try {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(address)))
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
        // Spotify's own address goes straight into the app, with the words filled in.
        if (service == SPOTIFY && open("spotify:search:$words")) return
        if (!open(SERVICES[service].second + words)) {
            Toast.makeText(context, R.string.no_browser, Toast.LENGTH_LONG).show()
        }
    }
}
