package io.github.kalkanozgur.radiolet

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import android.util.Base64
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.SecureRandom
import java.text.ParsePosition
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlin.concurrent.thread

/** What is kept of the account, always written as a whole. */
data class SyncState(
    val device: String,
    /** The account the lines belong to; stays after signing out. */
    val account: String = "",
    val email: String = "",
    /** Google's key for this device, locked; empty when signed out or refused. */
    val key: String = "",
    val signedIn: Boolean = false,
    val history: Boolean = false,
    /** How far the server's clock is ahead, in ms. */
    val offset: Long = 0,
    /** The lines are newer than the lists: writing those was cut off. */
    val pending: Boolean = false,
    /** The others' files as they were read last: id and MD5. */
    val files: Map<String, String> = emptyMap(),
    /** MD5 of the own file and hash of what is in it. */
    val own: String = "",
    val sent: Int = 0,
    val lines: List<String> = emptyList(),
    /** The lists as the lines know them. */
    val seen: Local = Local(),
    /** The first lines of the [files] that only the user can write to, which say whose they are. */
    val heads: Map<String, String> = emptyMap(),
) {
    /** Nothing of this account has been written down yet, so what was taken out elsewhere is not known. */
    val isNew get() = !pending && seen.favorites.isEmpty() && seen.lists.isEmpty() && seen.history.isNullOrEmpty()

    /** Once Google refuses, nobody tells which devices are still trusted. */
    val canTell get() = signedIn && key.isNotEmpty()

    fun text(): String {
        val rows = mutableListOf(
            "device\t$device", "account\t$account", "email\t$email", "key\t$key", "signed_in\t$signedIn",
            "history\t$history", "offset\t$offset", "pending\t$pending", "own\t$own", "sent\t$sent",
        )
        fun add(name: String, text: String) = text.lines().filter(String::isNotEmpty).mapTo(rows) { "$name\t$it" }
        files.mapTo(rows) { (id, md5) -> "file\t$id\t$md5" }
        heads.mapTo(rows) { (id, head) -> "head\t$id\t$head" }
        lines.mapTo(rows) { "line\t$it" }
        add("fav", History.text(seen.favorites))
        add("lists", SongLists.text(seen.lists))
        add("heard", History.text(seen.history.orEmpty()))
        return rows.joinToString("\n")
    }

    companion object {
        /** Null when it is not one; [text] is this app's own file. */
        fun of(text: String): SyncState? {
            val rows = text.lines().groupBy({ it.substringBefore('\t') }, { it.substringAfter('\t', "") })
            fun one(name: String) = rows[name]?.first().orEmpty()
            fun all(name: String) = rows[name].orEmpty().joinToString("\n")
            return SyncState(
                one("device").takeIf { it.length == 16 } ?: return null,
                one("account"), one("email"), one("key"), one("signed_in").toBoolean(), one("history").toBoolean(),
                one("offset").toLongOrNull() ?: 0, one("pending").toBoolean(),
                rows["file"].orEmpty().associate { it.substringBefore('\t') to it.substringAfter('\t') },
                one("own"), one("sent").toIntOrNull() ?: 0, rows["line"].orEmpty(),
                Local(History.parse(all("fav")), SongLists.read(all("lists")), rows["heard"]?.let { History.parse(all("heard")) }),
                rows["head"].orEmpty().associate { it.substringBefore('\t') to it.substringAfter('\t') },
            )
        }
    }
}

/**
 * Signs in with Google and keeps the favorites, the lists and, if wanted, the history the same as on the
 * user's other devices, through the app's own files in the user's Drive (ADR-0015; docs/data-format.md, §4).
 * Everything that touches the lists runs on the main thread, where the rest of the app changes them too.
 */
object Account {
    private const val SCOPE = "https://www.googleapis.com/auth/drive.file"
    private const val OAUTH = "https://oauth2.googleapis.com/"
    private const val DRIVE = "https://www.googleapis.com/drive/v3/"
    private const val UPLOAD = "https://www.googleapis.com/upload/drive/v3/files/"
    private const val FOLDER = "application/vnd.google-apps.folder"
    private const val FIELDS = "id,name,mimeType,size,md5Checksum,shared"
    private const val JSON = "application/json"
    private val OURS = Regex("radiolet-[0-9a-f]{16}\\.txt")
    private val FILE_ID = Regex("[A-Za-z0-9_-]+")
    private const val AT_START = 3_000L
    private const val SOON = 30_000L
    private const val OFTEN = 15 * 60_000L

    /** The keys are given to the build, as they are not for the repository; without them nothing is offered. */
    val offered = BuildConfig.GOOGLE_ID.isNotEmpty()

    /** Of the last sync, for the row of the settings. */
    var status = R.string.up_to_date_lists
        private set

    /** Told when something to show has changed; on the main thread. */
    var changed: (() -> Unit)? = null
    var devicesChanged: (() -> Unit)? = null

    /** Signed in to an account that the songs here were not in: kept only after a yes. */
    var waiting: SyncState? = null
        private set
    private var waitingAccess: Access? = null

    private class Refused : IOException("refused")
    private class TooLarge : IOException("too large")
    private class Status(val code: Int, val error: String) : IOException("$code $error")

    private val handler by lazy { Handler(Looper.getMainLooper()) }
    private var kept: SyncState? = null
    private var busy = false

    /** Google's short key and until when it is good, by [System.nanoTime]; [locked] is the key it came from. */
    private class Access(val key: String, val until: Long, val locked: String)

    @Volatile
    private var access: Access? = null

    /** Signing out waits here for the exchange going on. */
    private var next: (() -> Unit)? = null

    // --- what is kept ---

    /** Not in the backup: two devices with the same name would write the same file. */
    private fun file(context: Context) = AtomicFile(File(context.noBackupFilesDir, "sync.txt"))

    fun state(context: Context): SyncState = kept ?: (
        try {
            SyncState.of(file(context).readFully().decodeToString())
        } catch (_: IOException) {
            null
        } ?: SyncState("%016x".format(SecureRandom().nextLong()))
        ).also { kept = it }

    private fun save(context: Context, state: SyncState) {
        History.put(file(context), state.text())
        kept = state
        devicesChanged?.invoke()
    }

    /** One that cannot be read must not look empty: its songs would be taken out everywhere. */
    private fun local(context: Context, history: Boolean) = Local(
        History.parse(History.load(context, History.FAVORITES)),
        SongLists.read(History.load(context, History.LISTS)),
        if (history) History.parse(History.load(context, History.SONGS)) else null,
        Levels.all(context),
    )

    private fun clock(state: SyncState) = System.currentTimeMillis() + state.offset

    private fun format() = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.ROOT).apply { isLenient = false }

    /** Writes the lists as the lines have them. */
    private fun put(context: Context, state: SyncState): SyncState {
        val old = local(context, state.history)
        val form = format()
        val new = Sync.apply(state.lines, old) { form.format(Date(it)) }
        if (new != old) {
            save(context, state.copy(pending = true))
            History.put(context, History.FAVORITES, History.text(new.favorites))
            History.put(context, History.LISTS, SongLists.text(new.lists))
            if (new.history != null) History.put(context, History.SONGS, History.text(new.history))
            Levels.put(context, new.loudness)
        }
        return state.copy(pending = false, seen = local(context, state.history)).also { save(context, it) }
    }

    /** Writes down what changed here; needs no network. */
    private fun note(context: Context, state: SyncState): SyncState {
        if (state.pending) return put(context, state)
        val now = local(context, state.history)
        val form = format()
        val by = Sync.Writer(state.device, clock(state)) { form.parse(it, ParsePosition(0))?.time }
        return state.copy(lines = Sync.changes(state.lines, now, state.seen, by), seen = now)
    }

    // --- the key, locked by the device ---

    private const val STORE = "AndroidKeyStore"
    private const val CIPHER = "AES/GCM/NoPadding"

    private fun secret(): SecretKey {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        (store.getKey("sync", null) as? SecretKey)?.let { return it }
        val use = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder("sync", use)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).apply { init(spec) }.generateKey()
    }

    private fun lock(text: String): String {
        val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.ENCRYPT_MODE, secret()) }
        return listOf(cipher.iv, cipher.doFinal(text.toByteArray())).joinToString(" ") { Base64.encodeToString(it, Base64.NO_WRAP) }
    }

    private fun unlock(text: String): String {
        val (iv, data) = text.split(' ').map { Base64.decode(it, Base64.NO_WRAP) }
        val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.DECRYPT_MODE, secret(), GCMParameterSpec(128, iv)) }
        return cipher.doFinal(data).decodeToString()
    }

    // --- Google; blocks ---

    private class Answer(val text: String, val date: Long) {
        val json get() = JSONObject(text)
    }

    private fun ask(method: String, url: String, kind: String, body: String?, key: String?): Answer {
        val connection = URL(url).openConnection() as HttpURLConnection
        connection.connectTimeout = 10_000
        connection.readTimeout = 20_000
        connection.requestMethod = method
        connection.useCaches = false
        // The key is for this server only.
        connection.instanceFollowRedirects = false
        connection.setRequestProperty("User-Agent", USER_AGENT)
        if (key != null) connection.setRequestProperty("Authorization", "Bearer $key")
        try {
            if (body != null) {
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", kind)
                connection.outputStream.use { it.write(body.toByteArray()) }
            }
            val good = connection.responseCode == 200
            val bytes = (if (good) connection.inputStream else connection.errorStream)?.use { readUpTo(it, Sync.LIMIT * 2) }
            val text = bytes?.decodeToString().orEmpty()
            if (good) return Answer(text, connection.date)
            val error = try {
                JSONObject(text).optString("error")
            } catch (_: JSONException) {
                ""
            }
            throw Status(connection.responseCode, error)
        } finally {
            connection.disconnect()
        }
    }

    private fun form(path: String, vararg fields: Pair<String, String>): JSONObject {
        val body = (listOf("client_id" to BuildConfig.GOOGLE_ID) + fields)
            .joinToString("&") { (name, value) -> "$name=" + URLEncoder.encode(value, "UTF-8") }
        return ask("POST", OAUTH + path, "application/x-www-form-urlencoded", body, null).json
    }

    private fun accessIn(keys: JSONObject, locked: String) =
        Access(keys.getString("access_token"), System.nanoTime() + (keys.optLong("expires_in") - 60) * 1_000_000_000, locked)

    private fun accessKey(locked: String): String {
        access?.run { if (this.locked == locked && System.nanoTime() - until < 0) return key }
        val refresh = try {
            unlock(locked)
        } catch (_: GeneralSecurityException) {
            throw Refused()
        } catch (_: RuntimeException) {
            throw Refused() // Empty, or a key store that lost its key.
        }
        return try {
            val keys = form("token", "client_secret" to BuildConfig.GOOGLE_SECRET, "grant_type" to "refresh_token", "refresh_token" to refresh)
            accessIn(keys, locked).also { access = it }.key
        } catch (e: Status) {
            // The key was taken back, or has run out.
            throw if (e.code == 400 || e.code == 401) Refused() else e
        }
    }

    /** Drive as the account sees it: only what this app wrote. One [key] to the end, whoever signs in meanwhile. */
    private class Drive(private val key: String) {
        fun ask(method: String, url: String, kind: String = "", body: String? = null) = try {
            ask(method, url, kind, body, key)
        } catch (e: Status) {
            // The next try gets a new one.
            if (e.code == 401) access = null
            throw e
        }

        /** shortcut: the first 100, go on with nextPageToken if anyone has more devices. */
        fun files() = ask("GET", "${DRIVE}files?q=trashed%3Dfalse&pageSize=100&fields=files($FIELDS)")

        fun create(json: JSONObject) = ask("POST", "${DRIVE}files?fields=$FIELDS", JSON, json.toString()).json

        fun write(id: String, text: String) =
            ask("PATCH", "$UPLOAD$id?uploadType=media&fields=$FIELDS", "text/plain", text).json
    }

    private fun filesIn(answer: Answer) =
        answer.json.getJSONArray("files").map { it }.filter { FILE_ID.matches(it.getString("id")) }

    private fun isFolder(file: JSONObject) = file.optString("mimeType") == FOLDER

    /** Does it on the main thread, so that no list changes meanwhile, and waits for it. */
    fun <T> onMain(what: () -> T): T {
        val task = FutureTask(what)
        handler.post(task)
        try {
            return task.get()
        } catch (e: ExecutionException) {
            throw e.cause as? IOException ?: e
        }
    }

    /** The whole own file: the lines after who this is and how its signature is known (ADR-0018). */
    private fun body(context: Context, state: SyncState, publicKey: String) =
        Sync.fileOf(state.device, state.lines, "\t${History.clean(Control.nameOf(context))}\t$publicKey")

    /** Takes the key for signing out of the own file, so that the other devices stop trusting it. */
    private fun retire(context: Context, key: String) {
        val state = onMain { state(context) }
        val drive = Drive(accessKey(key))
        val own = filesIn(drive.files()).find { it.optString("name") == "radiolet-${state.device}.txt" } ?: return
        drive.write(own.getString("id"), body(context, state, ""))
    }

    private fun exchange(context: Context) {
        val before = onMain { state(context) }
        val drive = Drive(accessKey(before.key))
        val answer = drive.files()
        val files = filesIn(answer)
        val name = "radiolet-${before.device}.txt"
        val others = files.filter {
            it.optString("name").let { n -> n != name && OURS.matches(n) } && it.optLong("size") <= Sync.LIMIT
        }.associate { it.getString("id") to it.optString("md5Checksum") }
        val texts = others.filter { (id, md5) -> before.files[id] != md5 }.mapValues { drive.ask("GET", "${DRIVE}files/${it.key}?alt=media").text }
        val read = texts.values.toList()
        val unshared = files.filter { !it.optBoolean("shared", true) }.map { it.getString("id") }.toSet()
        val state = onMain {
            val now = state(context)
            if (!now.signedIn || now.account != before.account) throw IOException("signed out")
            val offset = if (answer.date > 0) answer.date - System.currentTimeMillis() else now.offset
            val timed = now.copy(offset = offset)
            // At first what was taken out elsewhere, so that the songs here come after it and stay.
            val noted = note(context, if (timed.isNew) timed.copy(lines = Sync.merge(read + Sync.fileOf(timed.device, timed.lines), clock(timed))) else timed)
            val all = Sync.merge(read + Sync.fileOf(noted.device, noted.lines), clock(noted))
            val lines = if (noted.history) all else Sync.withoutHistory(all)
            // Allowed meanwhile: the files that were passed over have to be read for their history.
            val seen = if (noted.history == before.history) others else emptyMap()
            val heads = (now.heads + texts.mapValues { it.value.substringBefore('\n') }).filterKeys { it in others && it in unshared }
            put(context, noted.copy(lines = lines, files = seen, heads = heads)).also { History.changed?.invoke() }
        }
        val text = body(context, state, Control.publicKey())
        val sent = text.hashCode()
        val own = files.find { it.optString("name") == name }
        if (sent == state.sent && own?.optString("md5Checksum") == state.own) return
        if (text.toByteArray().size > Sync.LIMIT) throw TooLarge()
        val id = (own ?: run {
            val folder = files.find(::isFolder) ?: drive.create(JSONObject().put("name", "RadioLet").put("mimeType", FOLDER))
            val parents = org.json.JSONArray().put(folder.getString("id"))
            drive.create(JSONObject().put("name", name).put("mimeType", "text/plain").put("parents", parents))
        }).getString("id")
        val md5 = drive.write(id, text).optString("md5Checksum")
        onMain {
            // Signed out meanwhile: that is not taken back.
            val now = state(context)
            if (now.signedIn && now.account == state.account) save(context, now.copy(own = md5, sent = sent))
        }
    }

    private fun show(text: Int) {
        status = text
        changed?.invoke()
    }

    /** Runs one at a time beside the main thread and shows how it went. */
    private fun work(context: Context, what: () -> Unit) {
        if (busy) return
        busy = true
        show(R.string.syncing)
        thread {
            val text = try {
                what()
                R.string.up_to_date_lists
            } catch (_: Refused) {
                R.string.connect_again
            } catch (_: TooLarge) {
                R.string.file_too_large
            } catch (e: IOException) {
                TestLog.add("sync failed: $e")
                R.string.no_connection
            } catch (e: JSONException) {
                TestLog.add("sync failed: $e")
                R.string.no_connection
            }
            handler.post {
                busy = false
                if (text == R.string.connect_again) trySave(context) { it.copy(key = "") }
                Control.refresh(context)
                show(text)
                next?.also { next = null }?.invoke()
            }
        }
    }

    /** Losing one of these only costs another exchange, or another sign-in. */
    private fun trySave(context: Context, change: (SyncState) -> SyncState) = try {
        save(context, change(state(context)))
    } catch (e: IOException) {
        TestLog.add("sync not kept: $e")
    }

    // --- for the rest of the app, on the main thread ---

    private val timer = Any()

    private fun sync(context: Context, after: Long) {
        val app = context.applicationContext
        handler.removeCallbacksAndMessages(timer)
        handler.postAtTime({ sync(app) }, timer, SystemClock.uptimeMillis() + after)
    }

    fun start(context: Context) {
        if (!file(context).baseFile.exists()) return
        // Before anything changes in the lists, which would be taken for what was cut off.
        if (state(context).pending) trySave(context) { put(context, it) }
        if (offered) sync(context, AT_START)
    }

    fun sync(context: Context) {
        val app = context.applicationContext
        if (!offered || !state(app).signedIn) return
        sync(app, OFTEN)
        work(app) { exchange(app) }
    }

    /** A list changed here; the other devices get it a little later. */
    fun listChanged(context: Context) {
        if (!offered || !state(context).signedIn) return
        if (!state(context).isNew) trySave(context) { note(context, it) }
        sync(context, SOON)
    }

    /** The user cleared the history, which goes for the other devices too. Called before it is gone. */
    fun clearHistory(context: Context) {
        // Signed out, it is for this device alone.
        if (state(context).run { !signedIn || !history }) return
        trySave(context) {
            val noted = if (it.isNew) it else note(context, it)
            noted.copy(lines = Sync.cleared(noted.lines, noted.device, clock(noted)), seen = noted.seen.copy(history = emptyList()))
        }
        sync(context, SOON)
    }

    /** Whether the history goes along; without it this device neither writes nor carries any. */
    fun setHistory(context: Context, on: Boolean) {
        if (state(context).run { account.isEmpty() || history == on }) return
        trySave(context) {
            val noted = if (it.isNew) it else note(context, it)
            val lines = if (on) noted.lines else Sync.withoutHistory(noted.lines)
            noted.copy(history = on, files = emptyMap(), lines = lines, seen = noted.seen.copy(history = null))
        }
        sync(context)
    }

    /** What to type where; [cancelled] ends the waiting. */
    class Code(val code: String, val page: String) {
        @Volatile
        var cancelled = false
    }

    /**
     * Asks Google for a code to type on any other device, hands it to [show] and waits until that was done;
     * [failed] is told when it was not. Both on the main thread.
     */
    fun signIn(context: Context, history: Boolean, show: (Code) -> Unit, failed: () -> Unit) {
        val app = context.applicationContext
        thread {
            try {
                val asked = form("device/code", "scope" to SCOPE)
                val code = Code(asked.getString("user_code"), asked.getString("verification_url"))
                // Only Google's own page is opened.
                if (!code.page.startsWith("https://www.google.com/")) throw IOException("unknown page")
                handler.post { show(code) }
                val keys = await(asked, code) ?: return@thread
                // The user may leave the one permission unticked.
                if (SCOPE !in keys.getString("scope").split(' ')) throw IOException("not allowed")
                val locked = lock(keys.getString("refresh_token"))
                val fetched = accessIn(keys, locked)
                val user = Drive(fetched.key).ask("GET", "${DRIVE}about?fields=user(permissionId,emailAddress)").json.getJSONObject("user")
                handler.post { entered(app, user.getString("permissionId"), user.optString("emailAddress"), locked, history, fetched) }
            } catch (e: IOException) {
                TestLog.add("sign-in failed: $e")
                handler.post(failed)
            } catch (e: JSONException) {
                TestLog.add("sign-in failed: $e")
                handler.post(failed)
            } catch (e: GeneralSecurityException) {
                TestLog.add("sign-in failed: $e")
                handler.post(failed)
            }
        }
    }

    /** The keys once the code was typed; null when nobody waits for them any more. */
    private fun await(asked: JSONObject, code: Code): JSONObject? {
        var pause = asked.optLong("interval", 5)
        val end = System.nanoTime() + asked.optLong("expires_in", 1800) * 1_000_000_000
        while (System.nanoTime() - end < 0) {
            Thread.sleep(pause * 1000)
            if (code.cancelled) return null
            try {
                return form(
                    "token", "client_secret" to BuildConfig.GOOGLE_SECRET, "device_code" to asked.getString("device_code"),
                    "grant_type" to "urn:ietf:params:oauth:grant-type:device_code",
                )
            } catch (e: Status) {
                when (e.error) {
                    "authorization_pending" -> {}
                    "slow_down" -> pause += 5
                    else -> throw e
                }
            } catch (_: IOException) {
                // The phone was in another app, or the network away for a moment.
            }
        }
        throw IOException("too late")
    }

    private fun entered(context: Context, account: String, email: String, key: String, history: Boolean, fetched: Access) {
        val old = state(context)
        if (old.account == account) {
            access = fetched
            // Files already read are read again, as they may be wanted with their history now.
            trySave(context) { it.copy(email = email, key = key, signedIn = true, history = history, files = emptyMap()) }
            sync(context)
            return show(status)
        }
        waiting = SyncState(old.device, account, email, key, signedIn = true, history = history, offset = old.offset)
        waitingAccess = fetched
        if (old.account.isEmpty()) join(context, true) else changed?.invoke()
    }

    /** The answer to whether the songs here go to the [waiting] account. */
    fun join(context: Context, yes: Boolean) {
        val new = waiting ?: return
        waiting = null
        if (!yes) return
        access = waitingAccess
        trySave(context) { new }
        sync(context)
        changed?.invoke()
    }

    /** The lists and what is known of them stay, so the same account goes on where it was. */
    fun leave(context: Context, trash: Boolean) {
        val app = context.applicationContext
        if (busy) {
            next = { leave(app, trash) }
            return
        }
        val key = state(app).key
        work(app) {
            if (trash) {
                val drive = Drive(accessKey(key))
                for (file in filesIn(drive.files()).filter { isFolder(it) || OURS.matches(it.optString("name")) }) {
                    // To the trash, where the user can still get it back. Those in the folder went along.
                    drive.ask("PATCH", "${DRIVE}files/${file.getString("id")}?fields=$FIELDS", JSON, "{\"trashed\":true}")
                }
            } else {
                // Without network the old key stays there, but nobody has its other half any more.
                try {
                    retire(app, key)
                } catch (e: IOException) {
                    TestLog.add("key not taken back: $e")
                } catch (e: JSONException) {
                    TestLog.add("key not taken back: $e")
                }
            }
            Control.forgetKey()
            onMain { save(app, state(app).copy(signedIn = false, key = "", files = emptyMap(), heads = emptyMap(), own = "", sent = 0)) }
            access = null
        }
    }
}
