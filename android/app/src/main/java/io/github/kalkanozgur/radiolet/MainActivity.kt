package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.content.ComponentName
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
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

private const val SEARCH = 1

class MainActivity : Activity(), Player.Listener {
    private lateinit var title: TextView
    private lateinit var status: TextView
    private lateinit var toggle: ImageButton
    private lateinit var list: ListView
    private var stations = emptyList<Station>()
    private var connection: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null

    /** Picked in the search while the player was not connected yet. */
    private var pending: Station? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.main)
        title = findViewById(R.id.title)
        status = findViewById(R.id.status)
        toggle = findViewById(R.id.toggle)
        stations = Stations.load(this)
        findViewById<View>(R.id.search).setOnClickListener {
            startActivityForResult(Intent(this, SearchActivity::class.java), SEARCH)
        }
        findViewById<View>(R.id.add).setOnClickListener { edit(null) }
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
            requestFocus()
        }
        if (resources.getBoolean(R.bool.remote)) findViewById<TextView>(R.id.hint).setText(R.string.remote_hint)
    }

    /** Remote keys that do not reach the player on their own. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        when (code) {
            KeyEvent.KEYCODE_CHANNEL_UP -> controller?.seekToNext()
            KeyEvent.KEYCODE_CHANNEL_DOWN -> controller?.seekToPrevious()
            KeyEvent.KEYCODE_MENU -> list.selectedView?.let { openMenu(it, list.selectedItemPosition) }
            else -> return super.onKeyDown(code, event)
        }
        return true
    }

    override fun onStart() {
        super.onStart()
        val token = SessionToken(this, ComponentName(this, RadioService::class.java))
        val future = MediaController.Builder(this, token).buildAsync()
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
            setMediaItem(MediaItem.Builder().setMediaId(station.url).build())
            prepare()
            play()
        }
    }

    private fun isPlaying(station: Station) =
        controller?.run { playWhenReady && currentMediaItem?.mediaId == station.url } == true

    override fun onEvents(player: Player, events: Player.Events) = show()

    private fun show() {
        val player = controller
        val now = player?.currentMediaItem?.mediaMetadata
        val playing = player != null && player.playWhenReady && now != null
        title.text = now?.title ?: Stations.last(this)?.name ?: getString(R.string.app_name)
        val state = getString(
            when {
                !playing -> R.string.stopped
                player.playbackState != Player.STATE_READY -> R.string.connecting
                else -> R.string.playing
            },
        )
        status.text = listOfNotNull(state, now?.artist).joinToString(" · ")
        toggle.setImageResource(if (playing) R.drawable.ic_stop else R.drawable.ic_play)
        toggle.contentDescription = getString(if (playing) R.string.stop else R.string.play)
        rows.notifyDataSetChanged()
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
        fun swap(other: Int) = save(stations.toMutableList().apply { this[position] = set(other, station) })
        PopupMenu(this, row).apply {
            fun item(text: Int, action: () -> Unit) = menu.add(text).setOnMenuItemClickListener {
                action()
                true
            }
            item(R.string.edit) { edit(station) }
            if (position > 0) item(R.string.move_up) { swap(position - 1) }
            if (position < stations.lastIndex) item(R.string.move_down) { swap(position + 1) }
            item(R.string.delete) { save(stations - station) }
            show()
        }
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
            when {
                new == null -> url.error = getString(R.string.invalid)
                stations.any { it != old && it.url == new.url } -> url.error = getString(R.string.exists)
                save(if (old == null) stations + new else stations.map { if (it == old) new else it }) -> dialog.dismiss()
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
