package io.github.kalkanozgur.radiolet

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.system.ErrnoException
import android.system.OsConstants
import android.widget.ProgressBar
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlin.concurrent.thread

private const val RELEASES = "https://api.github.com/repos/kalkanozgur/radiolet/releases"
private const val FILES = "https://github.com/kalkanozgur/radiolet/releases/download/"

/** The phone and the television have their own releases, never the "latest" one: that is for Windows (ADR-0009). */
private val FILE_NAME = if (BuildConfig.TV) "radiolet-tv.apk" else "radiolet.apk"
val RELEASE_TAG = if (BuildConfig.TV) "tv-v" else "phone-v"
private const val MOST_APK = 32L * 1024 * 1024

class Release(val version: String, val url: String, val sha256: String) {
    /** Without what stands before it in the tag. */
    val name get() = version.substringAfterLast('v')
}

/**
 * Finds a newer release on GitHub and hands its APK to Android's installer, as `update.rs` does
 * for Windows. Only this repository's file is accepted, only with the SHA-256 GitHub states for
 * it; Android itself refuses a file signed with another key.
 */
@SuppressLint("StaticFieldLeak") // The screen and its window are let go when it pauses.
object Update {
    private var checked = false

    /** "1.2.3" as numbers; anything else, such as a pre-release, is never offered. */
    private fun numbers(version: String) =
        version.split('.').map { it.toIntOrNull() ?: return null }.takeIf { it.size == 3 }

    /** Whether [tag] is a later release of this app; one of another platform has another [prefix]. */
    fun newer(current: String, tag: String, prefix: String): Boolean {
        val old = numbers(current) ?: return false
        val new = numbers(tag.removePrefix(prefix)) ?: return false
        val first = old.indices.firstOrNull { old[it] != new[it] } ?: return false
        return new[first] > old[first]
    }

    private fun latest(): Release? {
        // shortcut: only the newest 30 releases of all platforms, page on when this app's could be older than that
        val all = JSONArray(download(RELEASES, 1_000_000).decodeToString())
        val release = (0 until all.length()).map { all.getJSONObject(it) }
            .firstOrNull { it.getString("tag_name").startsWith(RELEASE_TAG) } ?: return null
        val files = release.getJSONArray("assets")
        val file = (0 until files.length()).map { files.getJSONObject(it) }.firstOrNull {
            val url = it.optString("browser_download_url")
            url.startsWith(FILES) && url.endsWith("/$FILE_NAME")
        } ?: return null
        val digest = file.optString("digest")
        if (!digest.startsWith("sha256:")) return null
        return Release(release.getString("tag_name"), file.getString("browser_download_url"), digest.drop(7))
    }

    /** Once a start by itself, speaking up only when there is something; [asked] always answers. */
    fun check(activity: Activity, asked: Boolean) {
        if (!asked && checked) return
        checked = true
        if (asked) Toast.makeText(activity, R.string.searching, Toast.LENGTH_SHORT).show()
        val current = activity.packageManager.getPackageInfo(activity.packageName, 0).versionName.orEmpty()
        thread {
            var message = R.string.up_to_date
            val release = try {
                latest()?.takeIf { newer(current, it.version, RELEASE_TAG) }
            } catch (_: IOException) {
                message = R.string.update_failed
                null
            } catch (_: JSONException) {
                message = R.string.update_failed
                null
            }
            activity.runOnUiThread {
                if (activity.isFinishing || activity.isDestroyed) return@runOnUiThread
                if (release != null) {
                    offer(activity, release)
                } else if (asked) {
                    Toast.makeText(activity, message, Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    private fun offer(activity: Activity, release: Release) {
        val asks = Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()
        val lines = listOfNotNull(
            activity.getString(R.string.update_found, release.name),
            activity.getString(R.string.update_closes),
            if (asks) activity.getString(R.string.update_allow) else null,
        )
        AlertDialog.Builder(activity)
            .setMessage(lines.joinToString("\n\n"))
            .setPositiveButton(R.string.update_now) { _, _ -> install(activity.applicationContext, release) }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    // What follows is touched on the main thread only, but for [attempt].
    private const val TARGET = "update_target"
    private val handler by lazy { Handler(Looper.getMainLooper()) }

    /** Counts the tries; a download of an older one stops. */
    @Volatile
    private var attempt = 0
    private var wanted: Release? = null

    /** What the window says; 0 without one. */
    private var message = 0
    private var failed = false
    private var percent = 0

    /** Android's question, kept until its answer: it is lost when the app is left meanwhile. */
    private var question: Intent? = null

    /** From the back nothing may be opened, so it then waits for the app. */
    private var isAsked = false

    /** The session that Android has and has not answered yet. */
    private var session: Pair<PackageInstaller, Int>? = null
    private var front: Activity? = null
    private var dialog: AlertDialog? = null
    private var bar: ProgressBar? = null

    /** The window goes along to the next screen, and comes back with the app. */
    fun resumed(activity: Activity) {
        front = activity
        if (!isAsked) ask()
        show()
    }

    fun paused(activity: Activity) {
        if (front !== activity) return
        front = null
        hide()
    }

    private fun hide() {
        dialog?.dismiss()
        dialog = null
        bar = null
    }

    private fun say(text: Int, failed: Boolean = false) {
        // Only the download can be measured.
        if (text != R.string.update_loading) percent = 0
        message = text
        this.failed = failed
        show()
    }

    private fun show() {
        hide()
        val activity = front ?: return
        if (message == 0) return
        val builder = AlertDialog.Builder(activity)
            .setMessage(message)
            .setNegativeButton(if (failed) R.string.close else R.string.cancel) { _, _ -> stop() }
            .setOnCancelListener { stop() }
        if (failed) {
            builder.setPositiveButton(R.string.retry) { _, _ -> wanted?.let { install(activity.applicationContext, it) } }
        } else if (message == R.string.update_confirm) {
            builder.setPositiveButton(R.string.update_now) { _, _ ->
                ask()
                show()
            }
        } else {
            val side = (24 * activity.resources.displayMetrics.density).toInt()
            bar = ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal).apply {
                setPadding(side, side / 2, side, 0)
                isIndeterminate = percent == 0
                progress = percent
            }
            builder.setView(bar)
        }
        dialog = builder.create().apply {
            setCanceledOnTouchOutside(false)
            show()
        }
    }

    private fun stop() {
        attempt++
        message = 0
        question = null
        session?.run { abandon(first, second) }
        session = null
        hide()
    }

    private fun abandon(installer: PackageInstaller, id: Int) = try {
        installer.abandonSession(id)
    } catch (_: SecurityException) {
        // It has ended meanwhile.
    }

    private fun install(context: Context, release: Release) {
        val mine = ++attempt
        wanted = release
        percent = 0
        say(R.string.update_loading)
        fun post(text: Int, failed: Boolean = false) = handler.post { if (mine == attempt) say(text, failed) }
        thread {
            try {
                fill(context, release, mine) { post(it) }
            } catch (_: BadFile) {
                post(R.string.update_bad_file, true)
            } catch (e: IOException) {
                val full = (e.cause as? ErrnoException)?.errno == OsConstants.ENOSPC
                post(if (full) R.string.update_no_room else R.string.update_no_network, true)
            } catch (_: SecurityException) {
                post(R.string.update_failed, true)
            }
        }
    }

    private class BadFile : IOException()

    /** Streams the file straight into an install session and commits only if the hash matches. */
    private fun fill(context: Context, release: Release, mine: Int, say: (Int) -> Unit) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            var done = false
            try {
                val hash = MessageDigest.getInstance("SHA-256")
                val connection = URL(release.url).openConnection() as HttpURLConnection
                connection.connectTimeout = 15_000
                connection.readTimeout = 30_000
                connection.setRequestProperty("User-Agent", USER_AGENT)
                try {
                    connection.inputStream.use { from ->
                        val whole = connection.contentLength
                        session.openWrite(FILE_NAME, 0, -1).use { to ->
                            val part = ByteArray(65536)
                            var size = 0L
                            while (true) {
                                val count = from.read(part)
                                if (mine != attempt) return
                                if (count < 0) break
                                size += count
                                if (size > MOST_APK) throw BadFile()
                                hash.update(part, 0, count)
                                to.write(part, 0, count)
                                if (whole > 0) handler.post { if (mine == attempt) progress((size * 100 / whole).toInt()) }
                            }
                            say(R.string.update_checking)
                            session.fsync(to)
                        }
                    }
                } finally {
                    connection.disconnect()
                }
                val got = hash.digest().joinToString("") { "%02x".format(it) }
                if (!got.equals(release.sha256, true)) throw BadFile()
                val answer = Intent(context, InstallReceiver::class.java).putExtra(ATTEMPT, mine)
                val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or mutable
                if (mine != attempt) return
                state(context).edit().putString(TARGET, release.name).apply()
                session.commit(PendingIntent.getBroadcast(context, id, answer, flags).intentSender)
                done = true
                handler.post { if (mine == attempt) this.session = installer to id else abandon(installer, id) }
            } finally {
                if (!done) session.abandon()
            }
        }
    }

    private fun progress(now: Int) {
        percent = now
        bar?.run {
            isIndeterminate = now == 0
            progress = now
        }
    }

    const val ATTEMPT = "attempt"

    /** Android's answers to the session; those to a try that was given up are of no interest. */
    fun answer(intent: Intent) {
        // Android may have ended the app meanwhile, which then counts anew.
        if (attempt != 0 && intent.getIntExtra(ATTEMPT, 0) != attempt) return
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status != PackageInstaller.STATUS_PENDING_USER_ACTION) {
            session = null
            question = null
        }
        when (status) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                question = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_INTENT)
                }
                isAsked = false
                say(R.string.update_confirm)
                ask()
            }
            PackageInstaller.STATUS_SUCCESS -> stop()
            PackageInstaller.STATUS_FAILURE_ABORTED -> say(R.string.update_stopped, true)
            PackageInstaller.STATUS_FAILURE_STORAGE -> say(R.string.update_no_room, true)
            PackageInstaller.STATUS_FAILURE_CONFLICT, PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> say(R.string.update_conflict, true)
            else -> say(R.string.update_failed, true)
        }
    }

    private fun ask() {
        val activity = front ?: return
        val asked = question ?: return
        isAsked = true
        try {
            activity.startActivity(asked)
        } catch (_: ActivityNotFoundException) {
            say(R.string.update_failed, true)
        } catch (_: SecurityException) {
            say(R.string.update_failed, true)
        }
    }

    private fun state(context: Context) = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    /** Says that the update is in place: from the back, where newer versions may not show it, and once more when the app is opened. */
    fun tellDone(context: Context, opened: Boolean) {
        val target = state(context).getString(TARGET, null) ?: return
        if (target != context.packageManager.getPackageInfo(context.packageName, 0).versionName) return
        if (opened) state(context).edit().remove(TARGET).apply()
        Toast.makeText(context, Look.wrap(context).getString(R.string.update_done, target), Toast.LENGTH_LONG).show()
    }
}

/** Android answers here, and says when the app was replaced. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) Update.tellDone(context, opened = false) else Update.answer(intent)
    }
}
