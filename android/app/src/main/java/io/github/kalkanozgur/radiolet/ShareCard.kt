package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.RectF
import android.graphics.Typeface
import android.net.Uri
import android.provider.OpenableColumns
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import kotlin.concurrent.thread

/**
 * What is shared as a picture, the way a chat shows a link. The web page cannot give one:
 * the words of a link stand behind its "#" and reach no server (ADR-0006).
 */
object ShareCard {
    private const val WIDTH = 800
    private const val HEIGHT = 420
    private const val KEPT_MS = 24 * 60 * 60_000L

    fun folder(context: Context) = File(context.cacheDir, "share")

    /** The card with the link under it; [picture] may ask the network, it runs off the main thread. */
    fun send(activity: Activity, item: Share.Item, station: String, picture: () -> ByteArray?) {
        val text = Share.caption(item, station) ?: return
        thread {
            val art = picture()?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
            val card = draw(activity, item, station, art)
            val file = try {
                keep(activity, card)
            } catch (_: IOException) {
                null // The words go alone.
            }
            activity.runOnUiThread {
                val send = Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_TEXT, text).setType("text/plain")
                if (file != null) {
                    val address = Uri.parse("content://${activity.packageName}.share/${file.name}")
                    send.setType("image/jpeg").putExtra(Intent.EXTRA_STREAM, address).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    send.clipData = ClipData.newRawUri(null, address)
                }
                if (!activity.isDestroyed) activity.startActivity(Intent.createChooser(send, null))
            }
        }
    }

    /** A file of its own, as the chat may read it after the next one is shared. */
    private fun keep(context: Context, card: Bitmap): File {
        val folder = folder(context).apply { mkdirs() }
        val now = System.currentTimeMillis()
        folder.listFiles()?.filter { it.lastModified() < now - KEPT_MS }?.forEach(File::delete)
        val file = File(folder, "$now-0")
        file.outputStream().use { card.compress(Bitmap.CompressFormat.JPEG, 90, it) }
        return file
    }

    private fun draw(context: Context, item: Share.Item, station: String, art: Bitmap?): Bitmap {
        val card = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(card)
        canvas.drawColor(context.getColor(R.color.bar))
        val side = HEIGHT.toFloat()
        val paint = TextPaint(TextPaint.ANTI_ALIAS_FLAG or TextPaint.FILTER_BITMAP_FLAG)
        paint.color = context.getColor(R.color.raised)
        canvas.drawRect(0f, 0f, side, side, paint)
        if (art != null) {
            canvas.drawBitmap(art, null, RectF(0f, 0f, side, side), paint)
        } else {
            paint.color = context.getColor(R.color.accent)
            paint.textSize = 200f
            val letter = station.take(1).uppercase()
            canvas.drawText(letter, (side - paint.measureText(letter)) / 2, side / 2 + 70, paint)
        }
        var y = 36f
        fun write(text: String, size: Float, color: Int, bold: Boolean, lines: Int, at: Float = y) {
            val pen = TextPaint(TextPaint.ANTI_ALIAS_FLAG)
            pen.textSize = size
            pen.color = context.getColor(color)
            if (bold) pen.typeface = Typeface.DEFAULT_BOLD
            val words = StaticLayout.Builder.obtain(text, 0, text.length, pen, WIDTH - HEIGHT - 56)
                .setMaxLines(lines).setEllipsize(TextUtils.TruncateAt.END).build()
            canvas.save()
            canvas.translate(side + 28, at)
            words.draw(canvas)
            canvas.restore()
            y = at + words.height + 10
        }
        // "Artist - Title", as the stations send it.
        val parts = if (item.isSong) item.text.split(" - ", limit = 2) else listOf(item.text)
        write(parts.last(), 40f, R.color.text, true, 3)
        if (parts.size > 1) write(parts.first(), 32f, R.color.dim, false, 2)
        if (item.isSong && station.isNotEmpty()) write(station, 28f, R.color.accent, true, 1)
        write(context.getString(R.string.app_name), 24f, R.color.dim, false, 1, HEIGHT - 52f)
        return card
    }
}

/** Gives a shared card to the app that was picked, and to no other. */
class SharePictures : Pictures("image/jpeg", ShareCard::folder) {
    /** Mail apps ask for the name and the size. */
    override fun query(uri: Uri, columns: Array<String>?, where: String?, args: Array<String>?, order: String?): Cursor {
        val all = mapOf(OpenableColumns.DISPLAY_NAME to "radiolet.jpg", OpenableColumns.SIZE to file(uri).length())
        val asked = (columns?.toList() ?: all.keys.toList()).filter(all::containsKey)
        return MatrixCursor(asked.toTypedArray()).apply { addRow(asked.map(all::getValue)) }
    }
}
