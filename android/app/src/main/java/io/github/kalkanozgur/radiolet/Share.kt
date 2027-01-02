package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.view.View
import android.widget.PopupMenu
import java.net.URLDecoder
import java.net.URLEncoder

/** Links to a song or a station; the web app opens the same ones (ADR-0006). */
object Share {
    private const val PAGE = "https://kalkanozgur.github.io/radiolet/"
    private const val SONG = "song"
    private const val STATION = "station"

    data class Item(val isSong: Boolean, val text: String)

    /** The same rule as `validTitle` of the web app: nothing that hides or turns the words around. */
    private fun valid(text: String) = text.isNotBlank() && text.length <= 512 &&
        text.none { it.isISOControl() || it in '\u202a'..'\u202e' || it in '\u2066'..'\u2069' || it == '\ufffd' }

    fun link(item: Item): String? {
        if (!valid(item.text)) return null
        return "$PAGE#${if (item.isSong) SONG else STATION}=${URLEncoder.encode(item.text.trim(), "UTF-8")}"
    }

    /** The web app makes the Spotify playlist; names it would refuse stay here. */
    fun favoritesLink(songs: List<String>) = "$PAGE?web=1#favorites=" +
        URLEncoder.encode(songs.filter(::valid).joinToString("\n") { it.trim() }, "UTF-8")

    /** Any app can send an address here, so nothing in it is trusted. */
    private fun isOurs(address: String) = address.substringBefore('#').substringBefore('?') == PAGE

    /** The sender wants it to stay in the browser. */
    fun isWebOnly(address: String) =
        isOurs(address) && "web=1" in address.substringBefore('#').substringAfter('?', "").split('&')

    fun parse(address: String): Item? {
        val (kind, value) = address.substringAfter('#', "").split('=', limit = 2).takeIf { it.size == 2 } ?: return null
        if (!isOurs(address) || kind !in setOf(SONG, STATION) || '&' in value) return null
        val text = try {
            URLDecoder.decode(value, "UTF-8").trim()
        } catch (_: IllegalArgumentException) {
            return null
        }
        return Item(kind == SONG, text).takeIf { valid(text) }
    }

    /** Where this very version is downloaded; a test build has the page of the test builds. */
    fun versionLink(version: String) =
        "https://github.com/kalkanozgur/radiolet/releases/tag/" + if (TEST_BUILD.isEmpty()) RELEASE_TAG + version else "dev"

    /** The page that opens the form for faults and ideas and fills in where they come from; short enough for a QR code. */
    fun feedbackLink(place: String, version: String, device: String) =
        "${PAGE}feedback#$place/$version/${device.replace(Regex("[^A-Za-z0-9._-]+"), "-")}".take(Qr.MOST)

    /** The words that go with a link: the song, where it was heard, and the link itself. */
    fun caption(item: Item, station: String): String? {
        val link = link(item) ?: return null
        val heard = "📻 $station".takeIf { item.isSong && valid(station) }
        return listOfNotNull((if (item.isSong) "🎵 " else "📻 ") + item.text.trim(), heard, link).joinToString("\n")
    }

    fun copyLink(context: Context, item: Item) {
        Settings.copy(context, link(item) ?: return, R.string.link_copied)
    }

    fun send(activity: Activity, link: String) {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link)
        activity.startActivity(Intent.createChooser(send, null))
    }

    /** What a long press on a song offers. */
    fun openSongMenu(
        activity: Activity, anchor: View, heard: Heard, list: String? = null,
        closed: () -> Unit = {}, picture: () -> ByteArray?,
    ) {
        val song = heard.song
        val station = heard.station
        PopupMenu(activity, anchor).apply {
            menu.add(R.string.add_to_list).setOnMenuItemClickListener {
                activity.addToList(heard, closed)
                true
            }
            if (list != null) menu.add(R.string.take_from_list).setOnMenuItemClickListener {
                History.changeLists(activity) { SongLists.taken(it, list, song) }
                closed()
                true
            }
            menu.add(R.string.copy_song).setOnMenuItemClickListener {
                Settings.copy(activity, song, R.string.copied)
                true
            }
            menu.add(R.string.share).setOnMenuItemClickListener {
                ShareCard.send(activity, Item(true, song), station, picture)
                true
            }
            menu.add(R.string.copy_link).setOnMenuItemClickListener {
                copyLink(activity, Item(true, song))
                true
            }
            show()
        }
    }
}
