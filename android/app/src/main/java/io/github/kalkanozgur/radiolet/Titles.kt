package io.github.kalkanozgur.radiolet

import android.content.Context
import java.io.File
import java.io.IOException

/** The stations heard to name their songs; learned only from listening, kept as `titles.rs` keeps them. */
object Titles {
    private const val MOST = 500

    private fun file(context: Context) = File(context.filesDir, "songs.txt")

    @Synchronized
    fun known(context: Context): Set<String> = try {
        file(context).readLines().map { it.substringBefore('\t') }.toSet()
    } catch (_: IOException) {
        emptySet()
    }

    @Synchronized
    fun mark(context: Context, url: String) {
        val known = known(context)
        if (url in known) return
        try {
            file(context).writeText((known + url).toList().takeLast(MOST).joinToString("") { "$it\t1\n" })
        } catch (_: IOException) {
            // Listening brings the mark back.
        }
    }
}
