package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.widget.Toast
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlin.concurrent.thread

private const val LATEST = "https://api.github.com/repos/kalkanozgur/radiolet/releases/latest"
private const val FILES = "https://github.com/kalkanozgur/radiolet/releases/download/"
private const val FILE_NAME = "radiolet.apk"
private const val MOST_APK = 32L * 1024 * 1024

class Release(val version: String, val url: String, val sha256: String)

/**
 * Finds a newer release on GitHub and hands its APK to Android's installer, as `update.rs` does
 * for Windows. Only this repository's file is accepted, only with the SHA-256 GitHub states for
 * it; Android itself refuses a file signed with another key.
 */
object Update {
    private var checked = false

    /** "v1.2.3" as numbers; anything else, such as a pre-release, is never offered. */
    private fun numbers(version: String) =
        version.removePrefix("v").split('.').map { it.toIntOrNull() ?: return null }.takeIf { it.size == 3 }

    fun newer(current: String, tag: String): Boolean {
        val old = numbers(current) ?: return false
        val new = numbers(tag) ?: return false
        val first = old.indices.firstOrNull { old[it] != new[it] } ?: return false
        return new[first] > old[first]
    }

    private fun latest(): Release? {
        val release = JSONObject(download(LATEST, 1_000_000).decodeToString())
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
        val current = activity.packageManager.getPackageInfo(activity.packageName, 0).versionName.orEmpty()
        thread {
            var message = R.string.up_to_date
            val release = try {
                latest()?.takeIf { newer(current, it.version) }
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
        AlertDialog.Builder(activity)
            .setMessage(activity.getString(R.string.update_found, release.version))
            .setPositiveButton(R.string.update_now) { _, _ -> install(activity.applicationContext, release) }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    private fun install(context: Context, release: Release) {
        Toast.makeText(context, Look.wrap(context).getString(R.string.update_loading), Toast.LENGTH_LONG).show()
        thread {
            try {
                fill(context, release)
            } catch (_: IOException) {
                failed(context)
            } catch (_: SecurityException) {
                failed(context)
            }
        }
    }

    private fun failed(context: Context) {
        Handler(context.mainLooper).post { Toast.makeText(context, Look.wrap(context).getString(R.string.update_failed), Toast.LENGTH_LONG).show() }
    }

    /** Streams the file straight into an install session and commits only if the hash matches. */
    private fun fill(context: Context, release: Release) {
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
                        session.openWrite(FILE_NAME, 0, -1).use { to ->
                            val part = ByteArray(65536)
                            var size = 0L
                            while (true) {
                                val count = from.read(part)
                                if (count < 0) break
                                size += count
                                if (size > MOST_APK) throw IOException("too large")
                                hash.update(part, 0, count)
                                to.write(part, 0, count)
                            }
                            session.fsync(to)
                        }
                    }
                } finally {
                    connection.disconnect()
                }
                val got = hash.digest().joinToString("") { "%02x".format(it) }
                if (!got.equals(release.sha256, true)) throw IOException("hash mismatch")
                val answer = Intent(context, InstallReceiver::class.java)
                val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or mutable
                session.commit(PendingIntent.getBroadcast(context, id, answer, flags).intentSender)
                done = true
            } finally {
                if (!done) session.abandon()
            }
        }
    }
}

/** Android answers here: first it asks the user to confirm, later only a failure is of interest. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val confirm = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_INTENT)
                }
                confirm?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            }
            PackageInstaller.STATUS_SUCCESS, PackageInstaller.STATUS_FAILURE_ABORTED -> Unit
            else -> Toast.makeText(context, R.string.update_failed, Toast.LENGTH_LONG).show()
        }
    }
}
