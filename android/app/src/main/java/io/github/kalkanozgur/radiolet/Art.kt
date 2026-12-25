package io.github.kalkanozgur.radiolet

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONException
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.MessageDigest

/* Song covers from Deezer and station logos from radio-browser.info; all of it blocks. */

/** A picture or an answer is small; anything larger is not one. */
private const val MOST_BYTES = 200_000
private const val MOST_PIXELS = 1024

/** The whole body; fails when there is nothing, or more than [most] bytes. */
fun download(address: String, most: Int = MOST_BYTES): ByteArray {
    if (!address.startsWith("http://") && !address.startsWith("https://")) throw IOException("not a web address")
    val connection = URL(address).openConnection() as HttpURLConnection
    connection.connectTimeout = 5_000
    connection.readTimeout = 5_000
    connection.setRequestProperty("User-Agent", USER_AGENT)
    try {
        val all = ByteArrayOutputStream()
        connection.inputStream.use {
            val part = ByteArray(16_384)
            while (true) {
                val read = it.read(part)
                if (read < 0) break
                if (all.size() + read > most) throw IOException("too large")
                all.write(part, 0, read)
            }
        }
        if (all.size() == 0) throw IOException("empty")
        return all.toByteArray()
    } finally {
        connection.disconnect()
    }
}

class Track(val facts: String, val cover: ByteArray?)

/** A short genre and a four digit year, one of them alone, or nothing. */
fun songFacts(genre: String, date: String): String {
    val year = date.take(4).takeIf { it.length == 4 && it.all(Char::isDigit) && it != "0000" }
    val name = genre.filter { !it.isISOControl() }.take(24).trim()
    return listOfNotNull(name.takeIf(String::isNotEmpty), year).joinToString(" · ")
}

private fun deezer(path: String) = JSONObject(download("https://api.deezer.com/$path", 500_000).decodeToString())

/** What Deezer knows of the first song found for [words]; null when nothing, or it cannot be asked. */
fun findTrack(words: String): Track? = try {
    val album = deezer("search?limit=1&q=" + URLEncoder.encode(words, "UTF-8"))
        .getJSONArray("data").getJSONObject(0).getJSONObject("album")
    val cover = try {
        download(album.getString("cover_medium"))
    } catch (_: IOException) {
        null
    }
    // Genre and year are the album's; without them the cover still counts.
    val facts = try {
        val full = deezer("album/" + album.getLong("id"))
        val genre = full.optJSONObject("genres")?.optJSONArray("data")?.optJSONObject(0)?.optString("name")
        songFacts(genre.orEmpty(), full.optString("release_date"))
    } catch (_: IOException) {
        ""
    } catch (_: JSONException) {
        ""
    }
    Track(facts, cover)
} catch (_: IOException) {
    null
} catch (_: JSONException) {
    null
}

private val failed = HashSet<String>()

/**
 * The station's logo as a small PNG, fetched once and kept; null when it has none. When the
 * directory or the picture cannot be reached, the next start asks again.
 */
fun stationLogo(context: Context, station: Station): ByteArray? {
    val hash = MessageDigest.getInstance("SHA-256").digest(station.url.toByteArray())
    val name = hash.take(8).joinToString("") { "%02x".format(it) }
    val file = File(File(context.cacheDir, "logos").apply { mkdirs() }, name)
    if (file.exists()) return file.readBytes().takeIf { it.isNotEmpty() }
    synchronized(failed) { if (station.url in failed) return null }
    return try {
        val address = logoAddress(station)
        val logo = address?.let { small(download(it)) }
        file.writeBytes(logo ?: ByteArray(0))
        logo
    } catch (_: IOException) {
        synchronized(failed) { failed.add(station.url) }
        null
    } catch (_: JSONException) {
        null
    }
}

/** Decoded no larger than needed, and encoded again, so only a real picture is kept. */
private fun small(bytes: ByteArray): ByteArray? {
    val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, size)
    if (size.outWidth !in 1..MOST_PIXELS || size.outHeight !in 1..MOST_PIXELS) return null
    val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
    val out = ByteArrayOutputStream()
    Bitmap.createScaledBitmap(bitmap, 192, 192, true).compress(Bitmap.CompressFormat.PNG, 100, out)
    return out.toByteArray()
}
