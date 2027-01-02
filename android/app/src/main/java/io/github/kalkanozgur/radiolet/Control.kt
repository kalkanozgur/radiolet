package io.github.kalkanozgur.radiolet

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.math.BigInteger
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.security.GeneralSecurityException
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.SecureRandom
import java.security.Signature
import java.security.spec.X509EncodedKeySpec
import java.util.Timer
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.schedule
import kotlin.concurrent.thread

/** Another device of the account, as the first line of its file in Drive says; [key] is X and Y in hex. */
data class Peer(val id: String, val name: String, val key: String) {
    companion object {
        private val HEAD = Regex("radiolet-sync\t1\t([0-9a-f]{16})\t([^\t]*)\t([^\t]*)\t([0-9a-f]{128})(\t.*)?")

        fun of(head: String): Peer? {
            val (id, kind, name, key) = HEAD.matchEntire(head)?.destructured ?: return null
            return Peer(id, History.clean(name.ifEmpty { kind }), key)
        }
    }
}

/** What a device plays; [volume] is null where it cannot be changed, [items] are hash and name of the stations. */
data class Playing(
    val on: Boolean = false,
    val volume: Int? = null,
    val station: String = "",
    val name: String = "",
    val song: String = "",
    val items: List<Pair<String, String>> = emptyList(),
)

/** The messages between the devices of an account on one network (ADR-0018), the same as on Windows. */
object Messages {
    const val MOST = 64 * 1024
    private const val PATIENCE_MS = 3_000
    private const val ONCE_MS = 30_000L
    private const val MOST_WAITING = 16

    private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

    private fun unhex(text: String) = text.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    fun random(): String = hex(ByteArray(16).also { SecureRandom().nextBytes(it) })

    fun hashOf(url: String) = hex(MessageDigest.getInstance("SHA-256").digest(url.toByteArray())).take(16)

    // --- signing: Java wraps what the messages carry bare ---

    /** What stands before X and Y in a public P-256 key. */
    private val WRAP = unhex("3059301306072a8648ce3d020106082a8648ce3d03010703420004")
    private val SIGNATURE = Regex("[0-9a-f]{128}")

    /** X and Y of a public key as Java writes it. */
    fun bare(encoded: ByteArray) = hex(encoded.copyOfRange(encoded.size - 64, encoded.size))

    fun sign(key: PrivateKey, text: String): String {
        val der = Signature.getInstance("SHA256withECDSA").run {
            initSign(key)
            update(text.toByteArray())
            sign()
        }
        // 30 length, then twice 02 length number; the numbers have a zero in front or fewer bytes.
        val end = 4 + der[3]
        return listOf(der.copyOfRange(4, end), der.copyOfRange(end + 2, der.size))
            .joinToString("") { hex(it).padStart(64, '0').takeLast(64) }
    }

    fun isSigned(key: String, text: String, signature: String): Boolean {
        if (!SIGNATURE.matches(signature)) return false
        val numbers = signature.chunked(64).map { BigInteger(it, 16).toByteArray() }
            .fold(ByteArray(0)) { all, n -> all + byteArrayOf(2, n.size.toByte()) + n }
        return try {
            val public = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(WRAP + unhex(key)))
            Signature.getInstance("SHA256withECDSA").run {
                initVerify(public)
                update(text.toByteArray())
                verify(byteArrayOf(0x30, numbers.size.toByte()) + numbers)
            }
        } catch (_: GeneralSecurityException) {
            false
        }
    }

    /** The text before its last line, if that line is its signature. */
    private fun signed(text: String, key: String) =
        text.substringBeforeLast('\n').takeIf { '\n' in text && isSigned(key, it, text.substringAfterLast('\n')) }

    // --- what is played, as text ---

    private fun plain(text: String) = text.map { if (it.isISOControl()) ' ' else it }.joinToString("")

    fun text(now: Playing) = buildString {
        append("playing\t${if (now.on) 1 else 0}")
        if (now.volume != null) append("\nvolume\t${now.volume}")
        if (now.station.isNotEmpty()) append("\non\t${now.station}\t${plain(now.name)}\t${plain(now.song)}")
        var size = toString().toByteArray().size
        for ((hash, name) in now.items) {
            val item = "\nitem\t$hash\t${plain(name)}"
            size += item.toByteArray().size
            // The first line and the signature need some room, too.
            if (size > MOST - 1024) break
            append(item)
        }
    }

    fun parse(text: String) = text.split('\n').map { it.split('\t') }.fold(Playing()) { now, line ->
        when {
            line[0] == "playing" && line.size == 2 -> now.copy(on = line[1] == "1")
            line[0] == "volume" && line.size == 2 -> now.copy(volume = line[1].toIntOrNull()?.takeIf { it in 0..100 })
            line[0] == "on" && line.size == 4 -> now.copy(station = line[1], name = line[2], song = line[3])
            else -> now
        }
    }.copy(items = text.split('\n').map { it.split('\t') }.filter { it[0] == "item" && it.size == 3 }.map { it[1] to it[2] })

    // --- over the network; blocks ---

    /** A whole HTTP message: its first line and its body. */
    fun read(socket: Socket): Pair<String, String> {
        val end = System.nanoTime() + PATIENCE_MS * 1_000_000L
        val all = ByteArrayOutputStream()
        val part = ByteArray(4096)
        while (true) {
            // One letter for each byte, so that places in the text are those in the bytes.
            val text = all.toString("ISO-8859-1")
            val at = text.indexOf("\r\n\r\n")
            if (at >= 0) {
                val head = text.substring(0, at).lines()
                val size = head.firstOrNull { it.startsWith("content-length:", true) }?.substringAfter(':')?.trim()?.toIntOrNull()
                if (size == null || size !in 0..MOST) throw IOException("bad length")
                if (all.size() >= at + 4 + size) return head[0] to String(all.toByteArray(), at + 4, size)
            }
            val left = (end - System.nanoTime()) / 1_000_000
            if (left <= 0 || all.size() > MOST + 4096) throw IOException("too long")
            socket.soTimeout = left.toInt()
            val count = socket.getInputStream().read(part)
            if (count < 0) throw IOException("cut off")
            all.write(part, 0, count)
        }
    }

    fun write(socket: Socket, first: String, body: String) {
        val bytes = body.toByteArray()
        val head = "$first\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n"
        socket.getOutputStream().write(head.toByteArray() + bytes)
    }

    fun isNear(address: InetAddress?) = address is Inet4Address &&
        (address.isSiteLocalAddress || address.isLinkLocalAddress || address.isLoopbackAddress)

    private class Once(val number: String, val asker: String, val since: Long) {
        fun isGood() = System.nanoTime() - since < ONCE_MS * 1_000_000
    }

    private val waiting = ArrayDeque<Once>()

    /** What to answer; null when it is not for the asker. [act] does what was asked and tells what is played then. */
    @Synchronized
    fun answer(body: String, me: String, key: PrivateKey, peers: List<Peer>, act: (String, String) -> Playing): String? {
        val line = body.substringBefore('\n').split('\t')
        val peer = peers.find { it.id == line.getOrNull(2) } ?: return null
        if (line.size == 3 && line[0] == "radiolet-hello" && line[1] == "1") {
            waiting.removeAll { !it.isGood() }
            if (waiting.size == MOST_WAITING) waiting.removeFirst()
            val number = random()
            waiting += Once(number, peer.id, System.nanoTime())
            return "radiolet-hello\t1\t$me\t$number"
        }
        if (line.size != 8 || line[0] != "radiolet-control" || line[1] != "1" || line[3] != me) return null
        signed(body, peer.key) ?: return null
        val once = waiting.find { it.number == line[4] && it.asker == peer.id && it.isGood() } ?: return null
        waiting.remove(once)
        val told = "radiolet-answer\t1\t$me\t${peer.id}\t${line[5]}\n" + text(act(line[6], line[7]))
        return "$told\n${sign(key, told)}"
    }

    private fun post(to: InetSocketAddress, body: String): String = Socket().use {
        it.connect(to, 1_000)
        write(it, "POST / HTTP/1.1\r\nHost: ${to.address.hostAddress}:${to.port}", body)
        val (first, answer) = read(it)
        if (first.startsWith("HTTP/1.1 200")) answer else throw IOException(first)
    }

    /** Tells the device there what to do, if it is the one that is meant; who it is and what it plays then. */
    fun tell(to: InetSocketAddress, me: String, key: PrivateKey, peers: List<Peer>, toWhom: Peer?, what: String, value: String): Pair<Peer, Playing> {
        val hello = post(to, "radiolet-hello\t1\t$me").split('\t')
        val peer = peers.find { hello.size == 4 && hello[0] == "radiolet-hello" && it.id == hello[2] } ?: throw IOException("unknown")
        // Another one may have the address by now.
        if (toWhom != null && toWhom != peer) throw IOException("another device")
        val own = random()
        val ask = "radiolet-control\t1\t$me\t${peer.id}\t${hello[3]}\t$own\t$what\t$value"
        val told = signed(post(to, "$ask\n${sign(key, ask)}"), peer.key) ?: throw IOException("not signed")
        val head = "radiolet-answer\t1\t${peer.id}\t$me\t$own\n"
        if (!told.startsWith(head)) throw IOException("another answer")
        return peer to parse(told.removePrefix(head))
    }
}

/** Finds the user's other devices on the network and lets them control this one if the settings allow it. */
object Control {
    private const val STORE = "AndroidKeyStore"
    private const val ALIAS = "sign"
    private const val TYPE = "_radiolet._tcp"
    private const val MOST_FOUND = 32
    private const val AT_MOST_MS = 10_000L
    private val timer by lazy { Timer(true) }

    class Found(val at: InetSocketAddress, val peer: Peer, val now: Playing)

    /** Android 17 asks the user before an app may talk to the network at home. */
    const val PERMISSION = "android.permission.ACCESS_LOCAL_NETWORK"

    fun isAllowed(context: Context) =
        Build.VERSION.SDK_INT < 37 || context.checkSelfPermission(PERMISSION) == android.content.pm.PackageManager.PERMISSION_GRANTED

    fun nameOf(context: Context): String =
        android.provider.Settings.Global.getString(context.contentResolver, "device_name") ?: Build.MODEL

    // --- the key of this device, which never leaves it ---

    @Synchronized
    private fun entry(): KeyStore.PrivateKeyEntry {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        if (!store.containsAlias(ALIAS)) {
            val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(java.security.spec.ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .build()
            KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).apply { initialize(spec) }.generateKeyPair()
        }
        return store.getEntry(ALIAS, null) as? KeyStore.PrivateKeyEntry ?: throw GeneralSecurityException("no key")
    }

    /** Some key stores fail with unchecked exceptions; without a key there is only no control. */
    private fun <T> orNull(what: () -> T): T? = try {
        what()
    } catch (e: GeneralSecurityException) {
        TestLog.add("control: $e")
        null
    } catch (e: RuntimeException) {
        TestLog.add("control: $e")
        null
    }

    /** The next one is another: this device signed out. */
    fun forgetKey() = orNull { KeyStore.getInstance(STORE).apply { load(null) }.deleteEntry(ALIAS) }

    /** X and Y in hex, or nothing; slow at first. */
    fun publicKey() = orNull { Messages.bare(entry().certificate.publicKey.encoded) }.orEmpty()

    // --- being told ---

    private var act: ((String, String) -> Playing)? = null
    private var server: ServerSocket? = null
    private var shown: NsdManager.RegistrationListener? = null
    private var lock: WifiManager.MulticastLock? = null

    /** The radio is there and can be told, or with null is gone. On the main thread, as [refresh]. */
    fun serve(context: Context, act: ((String, String) -> Playing)?) {
        this.act = act
        refresh(context)
    }

    /** Listens while there is a radio, the settings allow it and the account is there. */
    fun refresh(context: Context) {
        val app = context.applicationContext
        val want = act != null && Account.offered && Settings.on(app, Settings.REMOTE) && Account.state(app).canTell && isAllowed(app)
        if (want == (server != null)) return
        val nsd = app.getSystemService(NsdManager::class.java)
        if (!want) {
            server?.close()
            server = null
            try {
                shown?.let(nsd::unregisterService)
            } catch (_: IllegalArgumentException) {
                // It was never shown.
            }
            shown = null
            lock?.release()
            lock = null
            return
        }
        val socket = try {
            ServerSocket(0)
        } catch (e: IOException) {
            return TestLog.add("control: $e")
        }
        server = socket
        lock = hold(app)
        // A name that says nothing of the device or the person.
        val service = NsdServiceInfo().apply {
            serviceName = Messages.random().take(16)
            serviceType = TYPE
            port = socket.localPort
        }
        shown = Shown().also { nsd.registerService(service, NsdManager.PROTOCOL_DNS_SD, it) }
        thread { listen(app, socket) }
    }

    private class Shown : NsdManager.RegistrationListener {
        override fun onServiceRegistered(service: NsdServiceInfo) = TestLog.add("control shown")
        override fun onRegistrationFailed(service: NsdServiceInfo, error: Int) = TestLog.add("control not shown: $error")
        override fun onServiceUnregistered(service: NsdServiceInfo) {}
        override fun onUnregistrationFailed(service: NsdServiceInfo, error: Int) {}
    }

    /** Many phones drop what is sent to everyone unless an app asks for it. */
    private fun hold(app: Context) = app.getSystemService(WifiManager::class.java)?.createMulticastLock("radiolet")?.apply {
        setReferenceCounted(false)
        acquire()
    }

    private fun peers(app: Context) = Account.onMain { Account.state(app).run { if (canTell) device to heads.values.mapNotNull(Peer::of) else null } }

    private fun listen(app: Context, server: ServerSocket) {
        while (!server.isClosed) {
            try {
                server.accept().use { socket ->
                    // Ends the writing, too, which has no end of its own.
                    val end = timer.schedule(AT_MOST_MS) { close(socket) }
                    try {
                        if (Messages.isNear(socket.inetAddress)) serve(app, server, socket)
                    } finally {
                        end.cancel()
                    }
                }
            } catch (_: IOException) {
                // Closed, or somebody who went away or sent something else. Not at full speed if it stays so.
                Thread.sleep(100)
            }
        }
    }

    private fun close(socket: Socket) = try {
        socket.close()
    } catch (_: IOException) {
    }

    private fun serve(app: Context, server: ServerSocket, socket: Socket) {
        val (first, body) = Messages.read(socket)
        val told = orNull {
            val (me, peers) = peers(app)?.takeIf { first.startsWith("POST / ") } ?: return@orNull null
            Messages.answer(body, me, entry().privateKey, peers) { what, value ->
                Account.onMain {
                    // Switched off while the message was being read.
                    if (server.isClosed) throw IOException("closed")
                    TestLog.add("told to $what")
                    act?.invoke(what, value) ?: Playing()
                }
            }
        }
        Messages.write(socket, if (told != null) "HTTP/1.1 200 OK" else "HTTP/1.1 403 Forbidden", told.orEmpty())
    }

    // --- telling; blocks ---

    /** What the device there plays after that; null when it did not answer. */
    fun tell(context: Context, at: InetSocketAddress, toWhom: Peer?, what: String, value: String = ""): Found? = orNull {
        try {
            val (me, peers) = peers(context.applicationContext) ?: return@orNull null
            val (peer, now) = Messages.tell(at, me, entry().privateKey, peers, toWhom, what, value)
            Found(at, peer, now)
        } catch (e: IOException) {
            TestLog.add("control: $e")
            null
        }
    }

    fun others(context: Context) = Account.state(context).run {
        if (!signedIn) emptyList() else heads.values.mapNotNull(Peer::of)
            .filter { it.id != device }.sortedWith(compareBy(Peer::name, Peer::id))
    }

    fun find(context: Context, ids: Set<String>, active: () -> Boolean, found: (Found) -> Unit) {
        val app = context.applicationContext
        val lock = hold(app)
        try {
            nearby(app, ids.toMutableSet(), active, found)
        } finally {
            lock?.release()
        }
    }

    private fun nearby(app: Context, pending: MutableSet<String>, active: () -> Boolean, found: (Found) -> Unit) {
        val nsd = app.getSystemService(NsdManager::class.java)
        val events = LinkedBlockingQueue<Any>()
        val done = Any()
        val unresolved = ArrayDeque<NsdServiceInfo>()
        var resolving = false
        val listener = object : NsdManager.DiscoveryListener {
            override fun onServiceFound(service: NsdServiceInfo) {
                events += service
            }
            override fun onServiceLost(service: NsdServiceInfo) {}
            override fun onDiscoveryStarted(type: String) {}
            override fun onDiscoveryStopped(type: String) {}
            override fun onStartDiscoveryFailed(type: String, error: Int) = TestLog.add("no search: $error")
            override fun onStopDiscoveryFailed(type: String, error: Int) {}
        }
        nsd.discoverServices(TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        val start = System.nanoTime()
        val addresses = linkedSetOf<InetSocketAddress>()
        var running = 0
        try {
            while (pending.isNotEmpty() && active()) {
                val left = 5_000 - (System.nanoTime() - start) / 1_000_000
                if ((left <= 0 || addresses.size >= MOST_FOUND) && running == 0 && !resolving) break
                if (!resolving && left > 0 && addresses.size < MOST_FOUND && unresolved.isNotEmpty()) {
                    val service = unresolved.removeFirst()
                    resolving = true
                    thread {
                        try {
                            events.put(resolve(nsd, service) ?: Unit)
                        } catch (e: RuntimeException) {
                            TestLog.add("control: $e")
                            events.put(Unit)
                        }
                    }
                }
                when (val event = events.poll(100, TimeUnit.MILLISECONDS)) {
                    is NsdServiceInfo -> unresolved.addLast(event)
                    Unit -> resolving = false
                    is InetSocketAddress -> {
                        resolving = false
                        val at = event
                        if (Messages.isNear(at.address) && addresses.add(at) && active()) {
                            running++
                            thread {
                                events.put(if (active()) tell(app, at, null, "status") ?: done else done)
                            }
                        }
                    }
                    is Found -> {
                        running--
                        if (pending.remove(event.peer.id)) found(event)
                    }
                    done -> running--
                }
            }
        } finally {
            try {
                nsd.stopServiceDiscovery(listener)
            } catch (_: IllegalArgumentException) {
                // It never began.
            }
        }
    }

    /** One at a time, as older Androids refuse a second one meanwhile. */
    @Suppress("DEPRECATION")
    private fun resolve(nsd: NsdManager, service: NsdServiceInfo): InetSocketAddress? {
        val answer = LinkedBlockingQueue<List<InetSocketAddress>>()
        nsd.resolveService(service, object : NsdManager.ResolveListener {
            override fun onResolveFailed(service: NsdServiceInfo, error: Int) {
                answer += emptyList<InetSocketAddress>()
            }
            override fun onServiceResolved(service: NsdServiceInfo) {
                val all = if (Build.VERSION.SDK_INT >= 34) service.hostAddresses else listOfNotNull(service.host)
                answer += all.filter { it is Inet4Address }.map { InetSocketAddress(it, service.port) }
            }
        })
        return answer.poll(2, TimeUnit.SECONDS)?.firstOrNull()
    }
}
