package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.format.DateFormat
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ListView
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.Toast
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import java.io.IOException
import java.util.Date

private const val SEARCH = 1
private const val NO_ANSWER_MS = 20_000L

class MainActivity : Activity(), Player.Listener, MediaController.Listener {
    private lateinit var title: TextView
    private lateinit var status: TextView
    private lateinit var now: View
    private lateinit var toggle: ImageButton
    private lateinit var sleep: View
    private lateinit var list: ListView
    private var stations = emptyList<Station>()
    private var connection: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null

    /** Picked in the search while the player was not connected yet. */
    private var pending: Station? = null

    /** Since when the station is being connected to, in uptime; 0 when it is not. */
    private var connectingSince = 0L

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.main)
        title = findViewById(R.id.title)
        status = findViewById(R.id.status)
        toggle = findViewById(R.id.toggle)
        now = findViewById(R.id.now)
        now.setOnClickListener { copySong() }
        stations = Stations.load(this)
        findViewById<View>(R.id.search).setOnClickListener {
            startActivityForResult(Intent(this, SearchActivity::class.java), SEARCH)
        }
        findViewById<View>(R.id.add).setOnClickListener { edit(null) }
        sleep = findViewById(R.id.sleep)
        sleep.setOnClickListener { openSleepMenu() }
        // With nothing loaded the service starts the last station.
        toggle.setOnClickListener { controller?.run { if (playWhenReady) pause() else play() } }
        list = findViewById(R.id.list)
        list.apply {
            emptyView = this@MainActivity.findViewById(R.id.empty)
            adapter = rows
            setOnItemClickListener { _, _, position, _ ->
                val station = stations[position]
                if (isPlaying(station)) controller?.pause() else play(station)
            }
            setOnItemLongClickListener { _, row, position, _ ->
                openMenu(row, position)
                true
            }
            // On a TV one press then plays the last station.
            Stations.last(this@MainActivity)?.let { setSelection(stations.indexOf(it)) }
            requestFocus()
        }
        if (resources.getBoolean(R.bool.remote)) findViewById<TextView>(R.id.hint).setText(R.string.remote_hint)
    }

    /** Remote keys that do not reach the player on their own. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        when (code) {
            KeyEvent.KEYCODE_CHANNEL_UP -> controller?.seekToNext()
            KeyEvent.KEYCODE_CHANNEL_DOWN -> controller?.seekToPrevious()
            KeyEvent.KEYCODE_MENU -> Unit // on release, below
            else -> return super.onKeyDown(code, event)
        }
        return true
    }

    override fun onKeyUp(code: Int, event: KeyEvent): Boolean {
        if (code != KeyEvent.KEYCODE_MENU) return super.onKeyUp(code, event)
        // Opened on the press, the menu would get the release itself, and it closes on that.
        list.selectedView?.takeIf { list.hasFocus() }?.let { openMenu(it, list.selectedItemPosition) }
        return true
    }

    override fun onStart() {
        super.onStart()
        val token = SessionToken(this, ComponentName(this, RadioService::class.java))
        val future = MediaController.Builder(this, token).setListener(this).buildAsync()
        connection = future
        future.addListener({
            if (connection === future && !future.isCancelled) {
                controller = future.get().also { it.addListener(this) }
                pending?.let(::play)
                show()
            }
        }, Runnable::run)
        show()
    }

    override fun onStop() {
        connection?.let(MediaController::releaseFuture)
        connection = null
        controller = null
        super.onStop()
    }

    @Deprecated("The platform Activity has no other way without androidx.activity")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        if (request != SEARCH || result != RESULT_OK || data == null) return
        val name = data.getStringExtra(SearchActivity.NAME).orEmpty()
        val station = Stations.fromInput(name, data.getStringExtra(SearchActivity.URL).orEmpty()) ?: return
        if (stations.any { it.url == station.url } || save(stations + station)) play(station)
    }

    private fun play(station: Station) {
        val player = controller
        pending = if (player == null) station else null
        player?.run {
            setMediaItem(mediaItem(station))
            prepare()
            play()
        }
    }

    /** Only names the station; the service looks it up in the list. */
    private fun mediaItem(station: Station) = MediaItem.Builder().setMediaId(station.url).build()

    private fun isPlaying(station: Station) =
        isLoaded(station) && controller?.playWhenReady == true

    override fun onEvents(player: Player, events: Player.Events) {
        if (events.contains(Player.EVENT_MEDIA_ITEM_TRANSITION)) connectingSince = 0
        show()
    }

    override fun onExtrasChanged(controller: MediaController, extras: Bundle) = show()

    private fun show() {
        val player = controller
        val media = player?.currentMediaItem?.mediaMetadata
        val playing = player != null && player.playWhenReady && media != null
        val connecting = playing && player.playbackState != Player.STATE_READY
        val time = SystemClock.uptimeMillis()
        if (!connecting) {
            connectingSince = 0
        } else if (connectingSince == 0L) {
            connectingSince = time
            status.postDelayed(::show, NO_ANSWER_MS)
        }
        title.text = media?.title ?: Stations.last(this)?.name ?: getString(R.string.app_name)
        val state = getString(
            when {
                !playing -> R.string.stopped
                player.playbackSuppressionReason != Player.PLAYBACK_SUPPRESSION_REASON_NONE -> R.string.waiting
                connecting && time - connectingSince >= NO_ANSWER_MS -> R.string.no_answer
                connecting -> R.string.connecting
                else -> R.string.playing
            },
        )
        // TalkBack reads this line out every time it is set.
        val sleepAt = player?.sessionExtras?.getLong(SLEEP_AT)?.takeIf { it > 0 }
        val end = sleepAt?.let { getString(R.string.sleep_at, DateFormat.getTimeFormat(this).format(Date(it))) }
        val line = listOfNotNull(state, media?.artist, end).joinToString(" · ")
        val spoken = listOfNotNull(state, media?.station, end).joinToString(" · ")
        if (line != status.text.toString() || spoken != status.contentDescription?.toString()) {
            status.text = line
            status.contentDescription = spoken
        }
        toggle.setImageResource(if (playing) R.drawable.ic_stop else R.drawable.ic_play)
        toggle.contentDescription = getString(if (playing) R.string.stop else R.string.play)
        // Only a song has an artist line; on a TV the row would be a useless stop for the remote.
        now.isClickable = media?.artist != null && !resources.getBoolean(R.bool.remote)
        sleep.visibility = if (playing) View.VISIBLE else View.GONE
        rows.notifyDataSetChanged()
    }

    private fun copySong() {
        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(null, title.text))
        // Newer versions show it themselves.
        if (Build.VERSION.SDK_INT < 33) Toast.makeText(this, R.string.copied, Toast.LENGTH_SHORT).show()
    }

    private fun openSleepMenu() {
        PopupMenu(this, sleep).apply {
            for (minutes in intArrayOf(15, 30, 60, 0)) {
                val text = if (minutes == 0) getString(R.string.sleep_off) else getString(R.string.minutes, minutes)
                menu.add(text).setOnMenuItemClickListener {
                    controller?.sendCustomCommand(SLEEP, Bundle().apply { putInt(SLEEP_MINUTES, minutes) })
                    true
                }
            }
            show()
        }
    }

    private fun save(changed: List<Station>): Boolean {
        try {
            Stations.save(this, changed)
        } catch (e: IOException) {
            Toast.makeText(this, getString(R.string.write_failed, e.message), Toast.LENGTH_LONG).show()
            return false
        }
        stations = changed
        rows.notifyDataSetChanged()
        return true
    }

    private fun openMenu(row: View, position: Int) {
        val station = stations[position]
        fun swap(other: Int) {
            val saved = save(stations.toMutableList().apply { this[position] = set(other, station) })
            // The remote stays on the station, so it can be moved on.
            if (saved && !list.isInTouchMode) list.setSelection(other)
        }
        PopupMenu(this, row).apply {
            fun item(text: Int, action: () -> Unit) = menu.add(text).setOnMenuItemClickListener {
                action()
                true
            }
            item(R.string.edit) { edit(station) }
            if (position > 0) item(R.string.move_up) { swap(position - 1) }
            if (position < stations.lastIndex) item(R.string.move_down) { swap(position + 1) }
            item(R.string.delete) { delete(station) }
            show()
        }
    }

    private fun isLoaded(station: Station) = controller?.currentMediaItem?.mediaId == station.url

    private fun delete(station: Station) {
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.delete_question, station.name))
            .setPositiveButton(R.string.delete) { _, _ ->
                if (save(stations - station) && isLoaded(station)) {
                    controller?.pause()
                    controller?.clearMediaItems()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Changes [old], or adds a new station when there is none. */
    private fun edit(old: Station?) {
        val view = layoutInflater.inflate(R.layout.edit, findViewById(android.R.id.content), false)
        val name = view.findViewById<EditText>(R.id.name).apply { setText(old?.name) }
        val url = view.findViewById<EditText>(R.id.url).apply { setText(old?.url) }
        val dialog = AlertDialog.Builder(this)
            .setTitle(if (old == null) R.string.add_title else R.string.edit_title)
            .setView(view)
            .setPositiveButton(R.string.save, null)
            .setNegativeButton(R.string.cancel, null)
            .show()
        // Set here, not in the builder: that one closes the dialog even when the input is wrong.
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val new = Stations.fromInput(name.text.toString(), url.text.toString())
            // The error only shows on the field that has the focus.
            url.requestFocus()
            when {
                new == null -> url.error = getString(R.string.invalid)
                stations.any { it != old && it.url == new.url } -> url.error = getString(R.string.exists)
                save(if (old == null) stations + new else stations.map { if (it == old) new else it }) -> {
                    // Goes on playing under the new name; another address is connected to at once.
                    if (old != null && old != new && isLoaded(old)) controller?.replaceMediaItem(0, mediaItem(new))
                    dialog.dismiss()
                }
            }
        }
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = stations.size
        override fun getItem(position: Int) = stations[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old ?: layoutInflater.inflate(R.layout.row, parent, false)
            val station = stations[position]
            row.findViewById<TextView>(R.id.name).apply {
                text = station.name
                setTypeface(null, if (isPlaying(station)) Typeface.BOLD else Typeface.NORMAL)
                isActivated = isPlaying(station)
                contentDescription = if (isActivated) getString(R.string.row_playing, station.name) else null
            }
            row.findViewById<View>(R.id.more).apply {
                contentDescription = getString(R.string.more, station.name)
                setOnClickListener { openMenu(it, position) }
                // A remote cannot reach it inside a row; there a long press opens the menu.
                if (resources.getBoolean(R.bool.remote)) visibility = View.GONE
            }
            return row
        }
    }
}
