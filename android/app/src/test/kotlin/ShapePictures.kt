package com.playroadwright

import com.playroadwright.game.Point
import com.playroadwright.game.Stroke
import com.playroadwright.game.street
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

// The main screens on larger windows: a tablet on its side and upright,
// an unfolded Pixel Fold, and a phone in split screen. The bars, the menu
// and the sheets keep narrow and centred, as on iPad, and the sheets grow
// on a tall tablet.
class ShapePictures : Pictures() {
    private fun Picture.menu() = click("Menu")

    private fun Picture.roads() = click("Roads")

    // The street tool with its pin, after one tap on the map.
    private fun Picture.street() {
        session.street()
        settle()
        session.touch(Stroke(Point(130.0, 400.0), session.camera?.zoom ?: 1.0), ended = true)
        settle()
    }

    // The card of a home, as a tap on it shows.
    private fun Picture.card() {
        model.inspection.inspect(InspectionRequest.Map(115f, 305f, 16f))
        settle()
        assertNotNull(model.inspection.inspector.detail)
    }

    private fun Picture.towns() {
        click("Menu")
        click("Saved games")
    }

    private fun Picture.overview() {
        click("Menu")
        click("Town overview")
        waitFor("City level 1")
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
    @Test @Config(qualifiers = TABLET) fun tabletMenu() = picture("tablet-menu") { menu() }
    @Test @Config(qualifiers = TABLET) fun tabletRoads() = picture("tablet-roads") { roads() }
    @Test @Config(qualifiers = TABLET) fun tabletStreet() = picture("tablet-street") { street() }
    @Test @Config(qualifiers = TABLET) fun tabletCard() = picture("tablet-card") { card() }
    @Test @Config(qualifiers = TABLET) fun tabletTowns() = picture("tablet-towns") { towns() }
    @Test @Config(qualifiers = TABLET) fun tabletOverview() = picture("tablet-overview") { overview() }
    @Test @Config(qualifiers = TABLET) fun tabletSettings() = picture("tablet-settings") { settings() }

    @Test @Config(qualifiers = UPRIGHT) fun uprightMap() = picture("tabletport-map")
    @Test @Config(qualifiers = UPRIGHT) fun uprightMenu() = picture("tabletport-menu") { menu() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightRoads() = picture("tabletport-roads") { roads() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightStreet() = picture("tabletport-street") { street() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightCard() = picture("tabletport-card") { card() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightTowns() = picture("tabletport-towns") { towns() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightOverview() = picture("tabletport-overview") { overview() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightSettings() = picture("tabletport-settings") { settings() }
    @Test @Config(qualifiers = UPRIGHT) fun uprightLayers() = picture("tabletport-layers") { layers() }

    @Test @Config(qualifiers = FOLD) fun foldMap() = picture("fold-map")
    @Test @Config(qualifiers = FOLD) fun foldMenu() = picture("fold-menu") { menu() }
    @Test @Config(qualifiers = FOLD) fun foldRoads() = picture("fold-roads") { roads() }
    @Test @Config(qualifiers = FOLD) fun foldStreet() = picture("fold-street") { street() }
    @Test @Config(qualifiers = FOLD) fun foldCard() = picture("fold-card") { card() }
    @Test @Config(qualifiers = FOLD) fun foldTowns() = picture("fold-towns") { towns() }
    @Test @Config(qualifiers = FOLD) fun foldOverview() = picture("fold-overview") { overview() }
    @Test @Config(qualifiers = FOLD) fun foldSettings() = picture("fold-settings") { settings() }

    @Test @Config(qualifiers = SPLIT) fun splitRiver() = picture("split-river")
    @Test @Config(qualifiers = SPLIT) fun splitMenu() = picture("split-menu") { menu() }
    @Test @Config(qualifiers = SPLIT) fun splitRoads() = picture("split-roads") { roads() }
    @Test @Config(qualifiers = SPLIT) fun splitStreet() = picture("split-street") { street() }

    // A small phone on its side with a larger display size keeps the bar
    // on one row, as iOS does on any phone on its side.
    @Test @Config(qualifiers = SMALL) fun smallRiver() = picture("small-river")

    private companion object {
        // A Pixel Tablet on its side and upright.
        const val TABLET = "w1280dp-h800dp-land-xhdpi"
        const val UPRIGHT = "w800dp-h1280dp-port-xhdpi"
        // The inner screen of a Pixel Fold, open flat.
        const val FOLD = "w841dp-h701dp-land-420dpi"
        // A Pixel 7 sharing the screen with another app, upright.
        const val SPLIT = "w411dp-h420dp-port-xxhdpi"
        // A 360 by 640 point phone on its side, one display size up.
        const val SMALL = "w582dp-h310dp-land-xxhdpi"
    }
}
