package com.playroadwright

import com.playroadwright.game.overlays.MapLayer
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

// The menu in short windows: a phone on its side, split screen, a small
// phone on its side and large text. `menu` and `menu-landscape` in
// TownsPictures show the same menu on a Pixel 7.
// A Pixel 7 on its side, less the room its status bar and gesture bar take.
private const val WITH_BARS = "w915dp-h364dp-land-xxhdpi"

class MenuFitPictures : Pictures() {
    // On a Pixel 7 on its side every row shows at once, with no scroll.
    @Test
    @Config(qualifiers = "+land")
    fun turnedPhoneShowsEveryRow() = app {
        click("Menu")
        showsEveryRow()
    }

    // The same with the room the status bar and the gesture bar take on
    // a real phone, which Robolectric does not draw.
    @Test
    @Config(qualifiers = WITH_BARS)
    fun turnedWithBars() = picture("menu-fit-landscape-bars") {
        click("Menu")
        showsEveryRow()
    }

    // A map layer and a card left open take no room from the menu in a
    // short window: the card, the key and the pills wait until it closes.
    @Test
    @Config(qualifiers = WITH_BARS)
    fun turnedWithCardAndLayer() = picture("menu-fit-landscape-card") {
        cardAndLayer()
        click("Menu")
        showsEveryRow()
        for (hidden in listOf("Small residential", "Traffic flow", balance)) absent(hidden, "shows under the menu")
    }

    // The card, the key and the pills come back when the menu closes, and
    // a folded key stays folded.
    @Test
    @Config(qualifiers = WITH_BARS)
    fun cardReturns() = app {
        cardAndLayer()
        // A tap on the key's title folds it.
        click("Traffic flow")
        click("Menu")
        click("Close")
        for (shown in listOf("Small residential", "Traffic flow", balance)) find(shown)
        absent("<6", "shows: the key unfolded")
    }

    // On a phone held upright the card stays open above the menu.
    @Test fun uprightCardStaysAboveMenu() = picture("menu-fit-upright-card") {
        cardAndLayer()
        click("Menu")
        val card = find("Small residential").second.boundsInRoot
        assertTrue("the card runs into the menu", card.bottom <= find("Town overview").second.boundsInRoot.top)
    }

    // A new card while the menu is open closes the menu and shows the card.
    @Test
    @Config(qualifiers = WITH_BARS)
    fun newCardClosesMenu() = app {
        click("Menu")
        assertTrue(model.menu)
        cardAndLayer()
        assertFalse(model.menu)
        find("Small residential")
    }

    private fun Picture.cardAndLayer() {
        model.progress.layers.showLayer(MapLayer.FLOW)
        model.inspection.inspect(InspectionRequest.Map(115f, 305f, 16f))
        settle()
        assertNotNull(model.inspection.inspector.detail)
    }

    @Test
    @Config(qualifiers = "+land", fontScale = 1.35f)
    fun turnedLargeText() = picture("menu-fit-landscape-large-text") { click("Menu") }

    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun turnedLargestText() = picture("menu-fit-landscape-largest-text") { click("Menu") }

    @Test
    @Config(qualifiers = "w411dp-h420dp-port-xxhdpi")
    fun splitScreen() = picture("menu-fit-split-screen") { click("Menu") }

    @Test
    @Config(qualifiers = "w640dp-h360dp-land-xhdpi")
    fun smallTurned() = picture("menu-fit-small-landscape") { click("Menu") }

    // Every row shows whole, above the bar: no scroll has moved any of
    // it out of sight.
    private fun Picture.showsEveryRow() {
        settle()
        val bar = find("Close").second.boundsInRoot.top
        for (row in rows) {
            val node = find(row).second
            val bounds = node.boundsInRoot
            assertFalse("\"$row\" is scrolled out of sight", bounds.isEmpty)
            assertTrue("\"$row\" is cut off", bounds.height + 1 >= node.size.height)
            assertTrue("\"$row\" runs under the bar", bounds.bottom <= bar)
        }
    }

    // Fails when `label` is on the screen.
    private fun Picture.absent(label: String, fault: String) {
        assertTrue("\"$label\" $fault", runCatching { find(label) }.isFailure)
    }

    // The balance pill, read out as one.
    private val balance = "\$3,000, Day 1, 06:00"

    private val rows = listOf(
        "Town overview", "Towns & districts", "Fit town", "Saved games", "Settings", "All-tools copy",
        "Start sandbox")
}
