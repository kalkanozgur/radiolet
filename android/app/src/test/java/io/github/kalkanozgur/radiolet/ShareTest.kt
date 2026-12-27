package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ShareTest {
    private val page = "https://kalkanozgur.github.io/radiolet/"

    @Test
    fun aLinkComesBackAsItWas() {
        for (item in listOf(Share.Item(true, "Sezen Aksu - A&B = 100% #1+?"), Share.Item(false, "Radyo Adı"))) {
            assertEquals(item, Share.parse(Share.link(item)!!))
        }
        assertEquals("$page#station=Radyo+Ad%C4%B1", Share.link(Share.Item(false, "Radyo Adı")))
        // As Windows writes a space.
        assertEquals(Share.Item(true, "A - B"), Share.parse("$page#song=A%20-%20B"))
    }

    @Test
    fun theCaptionNamesTheSongAndTheStation() {
        assertEquals("🎵 A - B\n📻 Radyo\n$page#song=A+-+B", Share.caption(Share.Item(true, "A - B"), "Radyo"))
        assertEquals("🎵 A - B\n$page#song=A+-+B", Share.caption(Share.Item(true, "A - B"), "Ra\u202edyo"))
        assertEquals("📻 Radyo\n$page#station=Radyo", Share.caption(Share.Item(false, "Radyo"), "Radyo"))
        assertNull(Share.caption(Share.Item(true, "a\nb"), "Radyo"))
    }

    @Test
    fun refusesWhatIsNotAShareLink() {
        for (bad in listOf(
            page, "$page#", "$page#song=", "$page#song=%20", "$page#song=%zz", "$page#song=%00a", "$page#song=%FF",
            "$page#song=a%E2%80%AEb", "$page#song=a&station=b", "$page#url=a", "https://example.org/radiolet/#song=a",
            "$page#song=" + "a".repeat(513),
        )) {
            assertNull(bad, Share.parse(bad))
        }
        assertNull(Share.link(Share.Item(true, "a\nb")))
    }

    @Test
    fun favoritesGoToTheBrowserWithoutWhatItRefuses() {
        val link = Share.favoritesLink(listOf("A&B - Ç+1", "a\u202eb", " C - D "))
        assertEquals("$page?web=1#favorites=A%26B+-+%C3%87%2B1%0AC+-+D", link)
        assertTrue(Share.isWebOnly(link))
    }

    @Test
    fun onlyTheAddressSaysThatALinkStaysOnTheWeb() {
        assertTrue(Share.isWebOnly("$page?web=1#song=a"))
        assertFalse(Share.isWebOnly("$page#song=?web=1"))
        assertFalse(Share.isWebOnly("https://example.org/?web=1"))
    }
}
