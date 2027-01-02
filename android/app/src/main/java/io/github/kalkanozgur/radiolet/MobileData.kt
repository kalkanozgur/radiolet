package io.github.kalkanozgur.radiolet

import android.content.Context
import android.net.ConnectivityManager
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import java.util.Calendar
import java.util.concurrent.atomic.AtomicLong

/** What the radio streams took from mobile data in the calendar month. */
object MobileData {
    /** Where to warn, a place in [LIMITS]. */
    const val LIMIT = "mobile_limit"

    /** In MB; 0 is never. */
    val LIMITS = listOf(0, 250, 500, 1000)
    private const val MONTH = "mobile_month"
    private const val BYTES = "mobile_bytes"
    private const val WARNED = "mobile_warned"

    /** Not written down yet. */
    private val fresh = AtomicLong()

    /** Called on the main thread after the count has grown. */
    var changed: (() -> Unit)? = null

    private fun state(context: Context) = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    private fun month() = Calendar.getInstance().run { get(Calendar.YEAR) * 100 + get(Calendar.MONTH) }

    /** The bytes of [month], when those of [storedMonth] are known. */
    internal fun total(stored: Long, storedMonth: Int, month: Int, more: Long) = (if (storedMonth == month) stored else 0) + more

    private fun bytes(context: Context) =
        state(context).run { total(getLong(BYTES, 0), getInt(MONTH, 0), month(), fresh.get()) }

    fun megabytes(context: Context) = (bytes(context) / 1_000_000).toInt()

    fun limit(context: Context) = state(context).getInt(LIMIT, 2).coerceIn(LIMITS.indices)

    /** Once a month. */
    fun mustWarn(context: Context): Boolean {
        val limit = LIMITS[limit(context)]
        return limit > 0 && megabytes(context) >= limit && state(context).getInt(WARNED, 0) != month()
    }

    fun warned(context: Context) = state(context).edit().putInt(WARNED, month()).apply()

    /** From the main thread, once a minute and when the service ends. */
    fun save(context: Context) {
        val more = fresh.getAndSet(0)
        if (more == 0L) return
        val now = month()
        state(context).run {
            edit().putLong(BYTES, total(getLong(BYTES, 0), getInt(MONTH, 0), now, more)).putInt(MONTH, now).apply()
        }
        changed?.invoke()
    }

    /** A connection stays on the network it began on, so it is enough to look then. */
    @OptIn(UnstableApi::class)
    class Counter(context: Context) : TransferListener {
        private val networks = context.getSystemService(ConnectivityManager::class.java)

        @Volatile
        private var counts = false

        override fun onTransferInitializing(source: DataSource, dataSpec: DataSpec, isNetwork: Boolean) = Unit

        // Metered is also the Wi-Fi another phone makes of its mobile data.
        override fun onTransferStart(source: DataSource, dataSpec: DataSpec, isNetwork: Boolean) {
            counts = isNetwork && networks.isActiveNetworkMetered
        }

        override fun onBytesTransferred(source: DataSource, dataSpec: DataSpec, isNetwork: Boolean, bytesTransferred: Int) {
            if (counts) fresh.addAndGet(bytesTransferred.toLong())
        }

        override fun onTransferEnd(source: DataSource, dataSpec: DataSpec, isNetwork: Boolean) = Unit
    }
}
