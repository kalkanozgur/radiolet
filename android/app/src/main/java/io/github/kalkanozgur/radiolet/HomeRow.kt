package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.ContentProvider
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.graphics.RectF
import android.media.tv.TvContract
import android.media.tv.TvContract.Channels
import android.media.tv.TvContract.PreviewPrograms
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import androidx.annotation.RequiresApi
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import kotlin.concurrent.thread

/* What a press in the row asks the service for. */
const val PRESS_TOGGLE = "radiolet.TOGGLE"
const val PRESS_NEXT = "radiolet.NEXT"
const val PRESS_PREVIOUS = "radiolet.PREVIOUS"

/** With the station's address as its data. */
const val PRESS_STATION = "radiolet.STATION"
val PRESSES = setOf(PRESS_TOGGLE, PRESS_NEXT, PRESS_PREVIOUS, PRESS_STATION)

/**
 * The app's own row on the home screen of Android TV: previous, play or stop, next, and the stations.
 * The card there for what is playing is Google's; it has Open and Stop and takes no more buttons.
 */
@RequiresApi(26)
object HomeRow {
    private const val WIDTH = 480
    private const val HEIGHT = 270
    private const val PICTURE = 110

    private class Card(val name: String, val intent: Intent, val icon: Int = 0, val logo: ByteArray? = null)

    /** Writes the row anew when the list, a logo, the language or the app has changed. */
    fun refresh(context: Context) {
        val app = Look.wrap(context.applicationContext)
        thread {
            synchronized(this) {
                try {
                    write(app)
                } catch (e: RuntimeException) {
                    // Not every television keeps such rows, and its provider may refuse in any way.
                    TestLog.add("home row: $e")
                } catch (e: IOException) {
                    TestLog.add("home row: $e")
                }
            }
        }
    }

    private fun write(context: Context) {
        fun press(action: String, station: String? = null) = Intent(context, RowActivity::class.java)
            .setAction(action).setData(station?.let(Uri::parse))
        val cards = listOf(
            Card(context.getString(R.string.previous), press(PRESS_PREVIOUS), R.drawable.ic_previous),
            Card(context.getString(R.string.play_or_stop), press(PRESS_TOGGLE), R.drawable.ic_play),
            Card(context.getString(R.string.next), press(PRESS_NEXT), R.drawable.ic_next),
        ) + Stations.load(context).map { Card(it.name, press(PRESS_STATION, it.url), logo = stationLogo(context, it)) }

        val state = context.getSharedPreferences("row", Context.MODE_PRIVATE)
        val version = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
        val now = cards.joinToString("\n", "$version\n") { "${it.name} ${it.intent.dataString} ${it.logo?.size}" }
        val kept = state.getLong("channel", 0).takeIf { it != 0L && exists(context, it) }
        if (kept != null && state.getString("cards", "") == now) return
        val channel = kept ?: create(context)

        val folder = File(context.filesDir, "row")
        folder.deleteRecursively()
        folder.mkdirs()
        val rows = cards.mapIndexed { index, card ->
            // A new name each time, as the home screen keeps the pictures it has seen.
            val picture = "$index-${System.currentTimeMillis()}"
            File(folder, picture).writeBytes(png(draw(context, card)))
            ContentValues().apply {
                put(PreviewPrograms.COLUMN_CHANNEL_ID, channel)
                put(PreviewPrograms.COLUMN_TYPE, PreviewPrograms.TYPE_STATION)
                put(PreviewPrograms.COLUMN_TITLE, card.name)
                put(PreviewPrograms.COLUMN_POSTER_ART_URI, "content://${context.packageName}.row/$picture")
                put(PreviewPrograms.COLUMN_POSTER_ART_ASPECT_RATIO, PreviewPrograms.ASPECT_RATIO_16_9)
                put(PreviewPrograms.COLUMN_INTENT_URI, card.intent.toUri(Intent.URI_INTENT_SCHEME))
                put(PreviewPrograms.COLUMN_WEIGHT, cards.size - index)
            }
        }
        context.contentResolver.delete(TvContract.buildPreviewProgramsUriForChannel(channel), null, null)
        context.contentResolver.bulkInsert(PreviewPrograms.CONTENT_URI, rows.toTypedArray())
        state.edit().putLong("channel", channel).putString("cards", now).apply()
        TestLog.add("home row: ${rows.size} cards")
    }

    private fun exists(context: Context, channel: Long) = context.contentResolver
        .query(TvContract.buildChannelUri(channel), arrayOf(Channels._ID), null, null, null)
        ?.use { it.count > 0 } == true

    private fun create(context: Context): Long {
        val open = Intent(context, MainActivity::class.java)
        val values = ContentValues().apply {
            put(Channels.COLUMN_TYPE, Channels.TYPE_PREVIEW)
            put(Channels.COLUMN_DISPLAY_NAME, context.getString(R.string.app_name))
            put(Channels.COLUMN_APP_LINK_INTENT_URI, open.toUri(Intent.URI_INTENT_SCHEME))
        }
        val uri = context.contentResolver.insert(Channels.CONTENT_URI, values) ?: throw IOException("no channel")
        val channel = ContentUris.parseId(uri)
        val icon = Bitmap.createBitmap(160, 160, Bitmap.Config.ARGB_8888)
        context.getDrawable(R.mipmap.ic_launcher)?.run {
            setBounds(0, 0, icon.width, icon.height)
            draw(Canvas(icon))
        }
        context.contentResolver.openOutputStream(TvContract.buildChannelLogoUri(channel))?.use { it.write(png(icon)) }
        // The first row of an app is shown without asking the person, who can hide it on the home screen.
        TvContract.requestChannelBrowsable(context, channel)
        return channel
    }

    /** The name is part of the picture: the home screen writes it only under the card in focus. */
    private fun draw(context: Context, card: Card): Bitmap {
        val bitmap = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(if (card.icon != 0) 0xFF0F7A3A.toInt() else 0xFF1B2420.toInt())
        val paint = TextPaint(TextPaint.ANTI_ALIAS_FLAG or TextPaint.FILTER_BITMAP_FLAG).apply {
            color = Color.WHITE
            textSize = 38f
        }
        val words = StaticLayout.Builder.obtain(card.name, 0, card.name.length, paint, WIDTH - 40)
            .setAlignment(Layout.Alignment.ALIGN_CENTER)
            .setEllipsize(TextUtils.TruncateAt.END)
            .setMaxLines(2)
            .build()
        val logo = card.logo?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
        val picture = if (logo != null || card.icon != 0) PICTURE + 14 else 0
        val top = (HEIGHT - picture - words.height) / 2
        val place = Rect((WIDTH - PICTURE) / 2, top, (WIDTH + PICTURE) / 2, top + PICTURE)
        if (logo != null) {
            // Many logos are dark and see-through.
            canvas.drawRoundRect(RectF(place), 12f, 12f, paint)
            place.inset(6, 6)
            canvas.drawBitmap(logo, null, place, paint)
        }
        if (card.icon != 0) {
            context.getDrawable(card.icon)?.mutate()?.run {
                setTint(Color.WHITE)
                bounds = place
                draw(canvas)
            }
        }
        canvas.translate(20f, (top + picture).toFloat())
        words.draw(canvas)
        return bitmap
    }

    private fun png(bitmap: Bitmap) =
        ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
}

/** A press in the row: hands it to the radio and is gone, so that the home screen stays. Only the home screen can start it. */
class RowActivity : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        startService(Intent(this, RadioService::class.java).setAction(intent.action).setData(intent.data))
        finish()
    }
}

/** Gives the home screen, and nobody else, the pictures of the row. */
class RowPictures : Pictures("image/png", { File(it.filesDir, "row") })

/** Hands out the pictures that this app drew into one folder, and nothing else. */
abstract class Pictures(private val type: String, private val folder: (Context) -> File) : ContentProvider() {
    override fun onCreate() = true

    protected fun file(uri: Uri): File {
        val name = uri.lastPathSegment.orEmpty()
        return context?.let { File(folder(it), name) }?.takeIf { NAME.matches(name) } ?: throw FileNotFoundException(name)
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw FileNotFoundException(mode)
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri) = type
    override fun query(uri: Uri, columns: Array<String>?, where: String?, args: Array<String>?, order: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun update(uri: Uri, values: ContentValues?, where: String?, args: Array<String>?) = 0
    override fun delete(uri: Uri, where: String?, args: Array<String>?) = 0

    private companion object {
        val NAME = Regex("[0-9]+-[0-9]+")
    }
}
