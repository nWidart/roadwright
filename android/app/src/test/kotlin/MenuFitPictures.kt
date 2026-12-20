package com.playroadwright

import com.playroadwright.game.MapLayer
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

// The menu in short windows: a phone on its side, split screen, a small
// phone on its side and large text. `menu` and `menu-landscape` in
// TownsPictures show the same menu on a Pixel 7.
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
    @Config(qualifiers = "w915dp-h364dp-land-xxhdpi")
    fun turnedWithBars() = picture("menu-fit-landscape-bars") {
        click("Menu")
        showsEveryRow()
    }

    // A map layer and a card left open take no room from the menu: the
    // card waits under it until the menu closes.
    @Test
    @Config(qualifiers = "w915dp-h364dp-land-xxhdpi")
    fun turnedWithCardAndLayer() = picture("menu-fit-landscape-card") {
        cardAndLayer()
        click("Menu")
        showsEveryRow()
        assertTrue(runCatching { find("Small residential") }.isFailure)
    }

    // The card comes back when the menu closes.
    @Test
    @Config(qualifiers = "w915dp-h364dp-land-xxhdpi")
    fun cardReturns() = app {
        cardAndLayer()
        click("Menu")
        click("Close")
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
            assertTrue("\"$row\" is scrolled out of sight", !bounds.isEmpty)
            assertTrue("\"$row\" is cut off", bounds.height + 1 >= node.size.height)
            assertTrue("\"$row\" runs under the bar", bounds.bottom <= bar)
        }
    }

    private val rows = listOf(
        "Town overview", "Towns & districts", "Fit town", "Saved games", "Settings", "All-tools copy",
        "Start sandbox")
}
