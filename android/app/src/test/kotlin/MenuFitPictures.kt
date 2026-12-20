package com.playroadwright

import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// The menu in short windows: a phone on its side, split screen, a small
// phone on its side and large text. `menu` and `menu-landscape` in
// TownsPictures show the same menu on a Pixel 7.
class MenuFitPictures : Pictures() {
    // On a Pixel 7 on its side every row shows at once, with no scroll.
    @Test
    @Config(qualifiers = "+land")
    fun turnedPhoneShowsEveryRow() = app {
        click("Menu")
        settle()
        for (row in rows) shownWhole(row)
    }

    @Test
    @Config(qualifiers = "+land")
    fun turned() = picture("menu-fit-landscape") { click("Menu") }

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

    // A row shows whole: a scroll has not moved any of it out of sight.
    private fun Picture.shownWhole(label: String) {
        val (_, node) = find(label)
        val bounds = node.boundsInRoot
        assertTrue("\"$label\" is scrolled out of sight", !bounds.isEmpty)
        assertTrue("\"$label\" is cut off", bounds.height + 1 >= node.size.height)
    }

    private val rows = listOf(
        "Town overview", "Towns & districts", "Fit town", "Saved games", "Settings", "All-tools copy",
        "Start sandbox")
}
