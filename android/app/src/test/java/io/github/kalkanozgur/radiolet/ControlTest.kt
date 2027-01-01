package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import kotlin.concurrent.thread

class ControlTest {
    private fun keys(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()

    /** testdata/control.txt tests Windows too. */
    @Test
    fun signaturesHashesAndAnswersAreThoseOfWindows() {
        val lines = File("../../testdata/control.txt").readText().lines().filter { '\t' in it && !it.startsWith('#') }
        val key = lines.first().substringAfter('\t')
        for (line in lines.drop(1)) {
            val (kind, first, rest) = line.split('\t', limit = 3)
            when (kind) {
                "hash" -> assertEquals(rest, Messages.hashOf(first))
                "good" -> assertTrue(Messages.isSigned(key, rest, first))
                "bad" -> assertFalse(Messages.isSigned(key, rest, first))
                else -> {
                    val told = rest.replace('|', '\n')
                    assertTrue(Messages.isSigned(key, told, first))
                    val now = Messages.parse(told.substringAfter('\n'))
                    val items = listOf("12ba8f2c29e78a1f" to "Eksen Ş", "04b07fece29784fa" to "Bir & iki")
                    assertEquals(Playing(true, 40, items[0].first, "Eksen Ş", "A - B", items), now)
                    assertEquals(told.substringAfter('\n'), Messages.text(now))
                }
            }
        }
    }

    @Test
    fun aSignatureIsGoodForItsTextAndItsKeyAlone() {
        val (one, other) = keys() to keys()
        // Some of them have short numbers inside.
        repeat(300) {
            val signature = Messages.sign(one.private, "text $it")
            assertTrue(Messages.isSigned(Messages.bare(one.public.encoded), "text $it", signature))
            if (it < 3) assertFalse(Messages.isSigned(Messages.bare(other.public.encoded), "text $it", signature))
        }
        assertFalse(Messages.isSigned("0".repeat(128), "text", Messages.sign(one.private, "text")))
    }

    @Test
    fun aDeviceDoesWhatOneOfTheAccountSaysOnce() {
        val (a, b) = keys() to keys()
        val (idA, idB) = "a".repeat(16) to "b".repeat(16)
        val peers = listOf(Peer(idA, "a", Messages.bare(a.public.encoded)), Peer(idB, "b", Messages.bare(b.public.encoded)))
        fun ask(body: String) = Messages.answer(body, idB, b.private, peers) { what, value -> Playing(true, station = "x", name = what, song = value) }

        ServerSocket(0, 9, InetAddress.getLoopbackAddress()).use { server ->
            thread(isDaemon = true) {
                try {
                    while (true) server.accept().use {
                        val told = ask(Messages.read(it).second)
                        Messages.write(it, if (told != null) "HTTP/1.1 200 OK" else "HTTP/1.1 403 Forbidden", told.orEmpty())
                    }
                } catch (_: IOException) {
                }
            }
            val at = InetSocketAddress(server.inetAddress, server.localPort)
            val (peer, now) = Messages.tell(at, idA, a.private, peers, peers[1], "volume", "40")
            assertEquals("b volume 40", "${peer.name} ${now.name} ${now.song}")
            // Somebody who answers in the place of the device.
            val others = listOf(peers[0], peers[1].copy(key = peers[0].key))
            assertThrows(IOException::class.java) { Messages.tell(at, idA, a.private, others, null, "status", "") }
            // Another device of the account at the address of the one that is meant.
            assertThrows(IOException::class.java) { Messages.tell(at, idA, a.private, peers, peers[0], "stop", "") }
        }

        fun hello(id: String) = ask("radiolet-hello\t1\t$id")?.substringAfterLast('\t')
        fun signed(key: KeyPair, text: String) = ask("$text\n${Messages.sign(key.private, text)}")
        val stop = "radiolet-control\t1\t$idA\t$idB\t${hello(idA)}\t1\tstop\t"
        assertEquals(null, signed(b, stop))
        assertEquals(null, signed(a, stop.replace(idB, "c".repeat(16))))
        assertTrue(signed(a, stop) != null)
        assertEquals(null, signed(a, stop))
        assertEquals(null, hello("c".repeat(16)))
        assertEquals(null, signed(a, "radiolet-control\t1\t$idA\t$idB\t${hello(idB)}\t1\tstop\t"))
    }

    @Test
    fun aHeadSaysWhoADeviceIs() {
        val key = "0f".repeat(64)
        assertEquals(Peer("a".repeat(16), "Salon", key), Peer.of("radiolet-sync\t1\t${"a".repeat(16)}\tAndroid\tSalon\t$key"))
        assertEquals("Windows", Peer.of("radiolet-sync\t1\t${"a".repeat(16)}\tWindows\t\t$key")?.name)
        assertEquals(null, Peer.of("radiolet-sync\t1\t${"a".repeat(16)}\tWeb"))
        assertEquals(null, Peer.of("radiolet-sync\t1\t${"a".repeat(16)}\tAndroid\tSalon\t"))
    }

    @Test
    fun aLongListStillFitsAnAnswer() {
        val text = Messages.text(Playing(items = List(5000) { "%016x".format(it) to "ş".repeat(40) }))
        assertTrue(text.toByteArray().size < Messages.MOST - 512 && Messages.parse(text).items.size > 300)
    }

    /** Opening a port is for the user to decide (ADR-0016). */
    @Test
    fun startsOff() = assertTrue(Settings.REMOTE in Settings.STARTS_OFF)
}
