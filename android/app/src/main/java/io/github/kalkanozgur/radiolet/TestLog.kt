package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.ActivityManager
import android.app.Application
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.util.Log
import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors

/** Empty in a release: there nothing below is ever written. */
const val TEST_BUILD = BuildConfig.TEST_BUILD

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        if (TEST_BUILD.isNotEmpty()) TestLog.start(this)
        Account.start(this)
    }

    /** Covers of a page already closed would stay as long as the radio plays: nothing else asks for the memory. */
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level == TRIM_MEMORY_UI_HIDDEN) Runtime.getRuntime().gc()
    }
}

/**
 * What a test build did, for whoever looks into a fault. It stays on the device, in
 * `Android/data/<package>/files/test-log.txt`, until the tester shares it from About.
 * Names stations and songs; searched words are left out.
 */
object TestLog {
    private const val MAX_BYTES = 256 * 1024
    // More does not fit through a share.
    private const val SHARED = 90_000
    private val writer = Executors.newSingleThreadExecutor()
    private var file: File? = null

    fun start(app: Application) {
        file = File(app.getExternalFilesDir(null) ?: app.filesDir, "test-log.txt")
        add("--- $TEST_BUILD, ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}")
        if (Build.VERSION.SDK_INT >= 30) lastEnds(app)
        val system = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            // Written here: the process is gone before the writer gets to it.
            write(line("CRASH ${thread.name}\n${Log.getStackTraceString(error)}"))
            system?.uncaughtException(thread, error)
        }
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityStarted(activity: Activity) = add("open ${activity.javaClass.simpleName}")
            override fun onActivityStopped(activity: Activity) = add("hide ${activity.javaClass.simpleName}")
            override fun onActivityCreated(activity: Activity, state: Bundle?) = Unit
            override fun onActivityResumed(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) = Unit
            override fun onActivityDestroyed(activity: Activity) = Unit
        })
    }

    /** Why the app went away before: also what no handler sees, such as a hang or too little memory. */
    @androidx.annotation.RequiresApi(30)
    private fun lastEnds(app: Application) {
        for (end in app.getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(null, 0, 3)) {
            add("ended ${time(end.timestamp)}: reason ${end.reason}, ${end.description}, ${end.pss / 1024} MB")
        }
    }

    fun add(what: String) {
        if (TEST_BUILD.isEmpty()) return
        val line = line(what)
        writer.execute { write(line) }
    }

    @Synchronized
    private fun write(line: String) {
        Log.i("Radiolet", line)
        val file = file ?: return
        try {
            // The older half goes.
            if (file.length() > MAX_BYTES) file.writeText(file.readText().takeLast(MAX_BYTES / 2))
            file.appendText(line + "\n")
        } catch (e: IOException) {
            Log.w("Radiolet", e)
        }
    }

    private fun line(what: String) = "${time(System.currentTimeMillis())} $what"

    private fun time(at: Long): String = SimpleDateFormat("MM-dd HH:mm:ss.SSS", Locale.ROOT).format(Date(at))

    fun share(context: Context) {
        val text = try {
            file?.readText().orEmpty().takeLast(SHARED)
        } catch (e: IOException) {
            e.toString()
        }
        val send = Intent(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, "Radiolet $TEST_BUILD").putExtra(Intent.EXTRA_TEXT, text)
        context.startActivity(Intent.createChooser(send, null))
    }
}
