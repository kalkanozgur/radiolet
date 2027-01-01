package io.github.kalkanozgur.radiolet

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONException
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.MessageDigest
import java.text.Normalizer
import java.util.Locale

/* Songs from MusicBrainz, their covers from the Cover Art Archive, station logos from radio-browser.info; all of it blocks. */

/** A picture or an answer is small; anything larger is not one. */
private const val MOST_BYTES = 200_000
private const val MOST_PIXELS = 1024

/** The service is full now, and may not be in a second. */
class BusyException : IOException("busy")

/** The whole body; fails when there is nothing, or more than [most] bytes. */
fun download(address: String, most: Int = MOST_BYTES, agent: String = USER_AGENT): ByteArray {
    if (!address.startsWith("http://") && !address.startsWith("https://")) throw IOException("not a web address")
    val connection = URL(address).openConnection() as HttpURLConnection
    connection.connectTimeout = 5_000
    connection.readTimeout = 5_000
    connection.setRequestProperty("User-Agent", agent)
    try {
        if (connection.responseCode == HttpURLConnection.HTTP_UNAVAILABLE) throw BusyException()
        val all = connection.inputStream.use { readUpTo(it, most) }
        if (all.isEmpty()) throw IOException("empty")
        return all
    } finally {
        connection.disconnect()
    }
}

/** All of it; one that is larger is refused. */
fun readUpTo(from: InputStream, most: Int): ByteArray {
    val all = ByteArrayOutputStream()
    val part = ByteArray(16_384)
    while (true) {
        val read = from.read(part)
        if (read < 0) return all.toByteArray()
        if (all.size() + read > most) throw IOException("too large")
        all.write(part, 0, read)
    }
}

/** A song MusicBrainz knows: its artist, the year it came out, and the albums it is on, the likeliest cover first. */
class Track(val artist: String, val year: String, val albums: List<String>)

/** One of the recordings MusicBrainz answers with; [artistId] is its own name for the first artist. */
class Recording(val artist: String, val artistId: String, val title: String, val date: String, val albums: List<Album>)

/** The lower the [rank], the likelier it has the cover people know: an official album of the artist's own. */
class Album(val id: String, val rank: Int, val date: String)

/** Enough while the service refuses four questions of five, as it did when it was measured. */
private const val TRIES = 12

private const val MOST_ALBUMS = 3

/** A short genre and a four digit year, one of them alone, or nothing. */
fun songFacts(genre: String, date: String): String {
    val year = date.take(4).takeIf { it.length == 4 && it.all(Char::isDigit) && it != "0000" }
    val name = genre.filter { !it.isISOControl() }.take(24).trim().replaceFirstChar { it.uppercase(Locale.ROOT) }
    return listOfNotNull(name.takeIf(String::isNotEmpty), year).joinToString(" · ")
}

private val MARKS = Regex("\\p{Mn}+")
private val BETWEEN_WORDS = Regex("[^\\p{L}\\p{N}]+")
private val GUESTS = Regex("\\s(feat|ft)\\b.*", RegexOption.IGNORE_CASE)

/** What means something in the service's query language. */
private val SIGNS = Regex("[-+&|!(){}\\[\\]^\"~*?:\\\\/]")

private fun wordsOf(text: String) = Normalizer.normalize(text.lowercase(Locale.ROOT), Normalizer.Form.NFD)
    .replace(MARKS, "").replace('ı', 'i').split(BETWEEN_WORDS).filter(String::isNotEmpty).toSet()

/** Without guests and what stands in brackets, which only some write. */
private fun bare(text: String) = Settings.searchWords(text).replace(GUESTS, "")

/** The two names in "Artist - Title"; null when there are none. What follows a second dash is a remark. */
private fun namesIn(song: String) =
    song.split(" - ").map(::bare).takeIf { it.size > 1 }?.take(2)?.takeIf { names -> names.all { wordsOf(it).isNotEmpty() } }

/**
 * The [song] among the recordings found, or null: a catalogue this large always finds something. The whole
 * title has to be the same, and one artist's words all among the other's. Some stations write the title first.
 */
fun match(song: String, found: List<Recording>): Track? {
    val (first, second) = namesIn(song)?.map(::wordsOf) ?: return null
    fun same(artist: Set<String>, title: Set<String>, it: Recording): Boolean {
        val credit = wordsOf(it.artist)
        return wordsOf(bare(it.title)) == title && credit.isNotEmpty() && (credit.containsAll(artist) || artist.containsAll(credit))
    }
    val same = found.filter { same(first, second, it) }.ifEmpty { found.filter { same(second, first, it) } }
    val albums = same.flatMap { it.albums }.sortedWith(compareBy({ it.rank }, { it.date.ifEmpty { "9999" } }))
    return Track(
        same.firstOrNull()?.artistId ?: return null,
        same.map { it.date }.filter(String::isNotEmpty).minOrNull().orEmpty(),
        albums.map { it.id }.distinct(),
    )
}

private fun recording(it: JSONObject): Recording {
    val artists = it.getJSONArray("artist-credit").map { artist -> artist }
    val albums = it.optJSONArray("releases")?.map { release ->
        val group = release.getJSONObject("release-group")
        val kinds = group.optJSONArray("secondary-types")?.toString().orEmpty()
        val mixed = "Compilation" in kinds || "Various Artists" in release.optString("artist-credit")
        val rank = (if (release.optString("status") == "Official") 0 else 12) + (if (mixed) 6 else 0) +
            (if (kinds.isEmpty()) 0 else 3) + when (group.optString("primary-type")) { "Album" -> 0; "Single", "EP" -> 1; else -> 2 }
        Album(group.getString("id"), rank, release.optString("date"))
    }
    return Recording(
        artists.joinToString(" ") { artist -> artist.optString("name") },
        artists[0].getJSONObject("artist").getString("id"),
        it.optString("title"),
        it.optString("first-release-date"),
        albums.orEmpty(),
    )
}

/** What MusicBrainz knows of "Artist - Title"; null when nothing. It may take [tries] seconds. */
@Throws(IOException::class, JSONException::class)
fun findTrack(song: String, tries: Int = TRIES, wanted: () -> Boolean = { true }): Track? {
    val (first, second) = namesIn(song)?.map { History.normalize(it.replace(SIGNS, " ")) } ?: return null
    fun question(artist: String, title: String) = "(recording:\"$title\" AND artist:($artist))"
    val query = question(first, second) + " OR " + question(second, first)
    // Famous songs have hundreds of recordings, and the one people know may be anywhere among the first hundred.
    val answer = askBrainz("recording?limit=100&query=" + URLEncoder.encode(query, "UTF-8"), tries, wanted)
    return match(song, answer.getJSONArray("recordings").map(::recording))
}

/** The genre most people give an artist, rather one the station directory has too; empty when there is none. */
fun likeliest(genres: List<Pair<String, Int>>) =
    genres.maxWithOrNull(compareBy({ it.second }, { it.first in Taste.STYLES }))?.first.orEmpty()

@Throws(IOException::class, JSONException::class)
fun genreOf(track: Track, wanted: () -> Boolean): String =
    likeliest(
        askBrainz("artist/${track.artist}?inc=genres", TRIES, wanted).getJSONArray("genres")
            .map { it.optString("name") to it.optInt("count") },
    )

/** The cover of the first album that has one in the Cover Art Archive; null when none has. */
fun coverOf(track: Track): ByteArray? = track.albums.take(MOST_ALBUMS).firstNotNullOfOrNull {
    try {
        download("https://coverartarchive.org/release-group/$it/front-250")
    } catch (_: IOException) {
        null
    }
}

/** Whether Deezer's open catalogue knows the song: the shops themselves do not tell a program. */
@Throws(IOException::class, JSONException::class)
fun isReleased(words: String): Boolean {
    val address = "https://api.deezer.com/search?limit=1&q=" + URLEncoder.encode(words, "UTF-8")
    return JSONObject(download(address).decodeToString()).getInt("total") > 0
}

/** A file name for something that comes from the network. */
private fun nameOf(text: String) = MessageDigest.getInstance("SHA-256").digest(text.toByteArray())
    .take(8).joinToString("") { "%02x".format(it) }

/** Covers of the songs in the history, the favorites and the lists: for their rows, and for when a song is heard again. */
object Covers {
    private const val SIDE = 250

    private fun folder(context: Context) = File(context.filesDir, "covers")

    fun file(context: Context, song: String) = File(folder(context), nameOf(song))

    /** The one kept, unless an older version kept it, too small for anything but a row. */
    fun large(context: Context, song: String): ByteArray? {
        val bytes = file(context, song).takeIf(File::exists)?.readBytes() ?: return null
        return bytes.takeIf { sizeOf(it).outWidth >= SIDE }
    }

    /** For a row, where half the size is enough. */
    fun row(context: Context, song: String): Bitmap? {
        val bytes = file(context, song).takeIf(File::exists)?.readBytes() ?: return null
        val half = BitmapFactory.Options().apply { inSampleSize = if (sizeOf(bytes).outWidth >= SIDE) 2 else 1 }
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, half)
    }

    /** Keeps the cover of a song just heard. */
    fun keep(context: Context, song: String, picture: ByteArray) {
        prune(context)
        try {
            folder(context).mkdirs()
            file(context, song).writeBytes(small(picture, SIDE, Bitmap.CompressFormat.JPEG) ?: return)
        } catch (_: IOException) {
            return // The row shows the station's letter.
        }
        History.changed?.invoke()
    }

    /** Removes the pictures of songs that are in none of them any more. */
    fun prune(context: Context) {
        val listed = History.lists(context).flatMap { it.songs }
        val wanted = (History.songs(context) + History.favorites(context) + listed).map { nameOf(it.song) }.toSet()
        folder(context).listFiles()?.filter { it.name !in wanted }?.forEach(File::delete)
    }
}

private val failed = HashSet<String>()

/**
 * The station's logo as a small PNG, fetched once and kept; null when it has none. When the
 * directory or the picture cannot be reached, the next start asks again.
 */
fun stationLogo(context: Context, station: Station): ByteArray? {
    val file = File(File(context.cacheDir, "logos").apply { mkdirs() }, nameOf(station.url))
    if (file.exists()) return file.readBytes().takeIf { it.isNotEmpty() }
    synchronized(failed) { if (station.url in failed) return null }
    return try {
        val address = logoAddress(station)
        val logo = address?.let { small(download(it), 192, Bitmap.CompressFormat.PNG) }
        file.writeBytes(logo ?: ByteArray(0))
        logo
    } catch (_: IOException) {
        synchronized(failed) { failed.add(station.url) }
        null
    } catch (_: JSONException) {
        null
    }
}

private fun sizeOf(bytes: ByteArray) = BitmapFactory.Options().apply {
    inJustDecodeBounds = true
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, this)
}

/** Decoded no larger than needed, and encoded again, so only a real picture is kept. */
private fun small(bytes: ByteArray, side: Int, format: Bitmap.CompressFormat): ByteArray? {
    val size = sizeOf(bytes)
    if (size.outWidth !in 1..MOST_PIXELS || size.outHeight !in 1..MOST_PIXELS) return null
    val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
    val out = ByteArrayOutputStream()
    Bitmap.createScaledBitmap(bitmap, side, side, true).compress(format, 90, out)
    return out.toByteArray()
}
