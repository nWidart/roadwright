package com.playroadwright

import org.junit.Test
import org.robolectric.annotation.Config

// The main screens on larger windows: a tablet on its side and upright,
// an unfolded Pixel Fold, and a phone in split screen. The bars, the menu
// and the sheets keep narrow and centred, as on iPad, and the sheets grow
// on a tall tablet.
class ShapePictures : Pictures() {
    private fun Picture.overview() {
        click("Menu")
        click("Town overview")
        waitFor("City Level 1 …") { it.startsWith("City Level 1 · ") }
    }

    private fun Picture.settings() {
        click("Menu")
        click("Settings")
        find("Sound & haptics")
    }

    // The layer picker of Millbrook, the level 5 playtest, which has
    // every layer.
    private fun Picture.layers() {
        open(playtest("level-5"))
        click("Map layers")
    }

    @Test @Config(qualifiers = TABLET) fun tabletMap() = picture("tablet-map")
    @Test @Config(qualifiers = TABLET) fun tabletMenu() = picture("tablet-menu") { click("Menu") }
    @Test @Config(qualifiers = TABLET) fun tabletRoads() = picture("tablet-roads") { click("Roads") }
    @Test @Config(qualifiers = TABLET) fun tabletStreet() = picture("tablet-street") { pinStreet() }
    @Test @Config(qualifiers = TABLET) fun tabletCard() = picture("tablet-card") { homeCard() }
    @Test @Config(qualifiers = TABLET) fun tabletTowns() = picture("tablet-towns") { savedGames() }
    @Test @Config(qualifiers = TABLET) fun tabletOverview() = picture("tablet-overview") { overview() }
    @Test @Config(qualifiers = TABLET) fun tabletSettings() = picture("tablet-settings") { settings() }

    @Test @Config(qualifiers = UPRIGHT) fun uprightMap() = picture("tabletport-map")
    @Test @Config(qualifiers = UPRIGHT) fun uprightMenu() = picture("tabletport-menu") { click("Menu") }
    @Test @Config(qualifiers = UPRIGHT) fun uprightRoads() = picture("tabletport-roads") { click("Roads") }
    @Test @Config(qualifiers = UPRIGHT) fun uprightStreet() = picture("tabletport-street") { pinStreet() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightCard() = picture("tabletport-card") { homeCard() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightTowns() = picture("tabletport-towns") { savedGames() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightOverview() = picture("tabletport-overview") { overview() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightSettings() = picture("tabletport-settings") { settings() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightLayers() = picture("tabletport-layers") { layers() }

    @Test @Config(qualifiers = FOLD) fun foldMap() = picture("fold-map")
    @Test @Config(qualifiers = FOLD) fun foldMenu() = picture("fold-menu") { click("Menu") }
    @Test @Config(qualifiers = FOLD) fun foldRoads() = picture("fold-roads") { click("Roads") }
    @Test @Config(qualifiers = FOLD) fun foldStreet() = picture("fold-street") { pinStreet() }
    @Test @Config(qualifiers = FOLD) fun foldCard() = picture("fold-card") { homeCard() }
    @Test @Config(qualifiers = FOLD) fun foldTowns() = picture("fold-towns") { savedGames() }
    @Test @Config(qualifiers = FOLD) fun foldOverview() = picture("fold-overview") { overview() }
    @Test @Config(qualifiers = FOLD) fun foldSettings() = picture("fold-settings") { settings() }

    @Test @Config(qualifiers = SPLIT) fun splitRiver() = picture("split-river")
    @Test @Config(qualifiers = SPLIT) fun splitMenu() = picture("split-menu") { click("Menu") }
    @Test @Config(qualifiers = SPLIT) fun splitRoads() = picture("split-roads") { click("Roads") }
    @Test @Config(qualifiers = SPLIT) fun splitStreet() = picture("split-street") { pinStreet() }

    // A small phone on its side with a larger display size keeps the bar
    // on one row, as iOS does on any phone on its side.
    @Test @Config(qualifiers = SMALL) fun smallRiver() = picture("small-river")

    private companion object {
        // A Pixel Tablet on its side and upright.
        const val TABLET = "w1280dp-h800dp-land-xhdpi"
        const val UPRIGHT = "w800dp-h1280dp-port-xhdpi"
        // The inner screen of a Pixel Fold, open flat.
        const val FOLD = FOLD_INNER
        // A Pixel 7 sharing the screen with another app, upright.
        const val SPLIT = "w411dp-h420dp-port-xxhdpi"
        // A 360 by 640 point phone on its side, one display size up.
        const val SMALL = "w582dp-h310dp-land-xxhdpi"
    }
}
