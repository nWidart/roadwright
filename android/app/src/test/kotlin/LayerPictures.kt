package com.playroadwright

import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.game.Camera
import com.playroadwright.game.MapLayer
import com.playroadwright.game.MapLayers
import org.junit.Assert.assertEquals
import org.junit.Test
import org.robolectric.annotation.Config

// The layer picker, every map layer with its key, a filter with Find
// next, and the town statistics.
class LayerPictures : Pictures() {
    private val Picture.layers: MapLayers get() = model.progress.layers

    // A busy morning in Millbrook, the town of the level 5 playtest.
    private fun Picture.millbrook() {
        open(playtest("level-5"))
        step(1000)
    }

    private fun Picture.show(layer: MapLayer) {
        layers.showLayer(layer)
        settle()
        assertEquals(layer, layers.overlay?.layer)
    }

    // The statistics read the town on the worker's thread, which settle()
    // does not wait for. Wait until the sheet shows these words.
    private fun Picture.waitFor(text: String) {
        Picture.run("\"$text\" to show") { shows(activity.window.decorView, text) }
        settle()
    }

    private fun shows(view: View, text: String): Boolean = when (view) {
        is ViewRootForTest -> {
            view.updateSemanticsForTest()
            view.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false).any { node ->
                node.config.getOrNull(SemanticsProperties.Text)?.any { it.text == text } == true
            }
        }
        is ViewGroup -> (0 until view.childCount).any { shows(view.getChildAt(it), text) }
        else -> false
    }

    @Test fun picker() = picture("layers-picker") {
        millbrook()
        click("Map layers")
        click("Traffic flow")
    }

    @Test fun congestion() = picture("layers-congestion") {
        millbrook()
        show(MapLayer.CONGESTION)
    }

    @Test fun flow() = picture("layers-flow") {
        millbrook()
        session.camera = Camera(60.0, -60.0, 1.6)
        show(MapLayer.FLOW)
    }

    @Test fun usage() = picture("layers-usage") {
        millbrook()
        session.camera = Camera(60.0, -60.0, 1.6)
        show(MapLayer.USAGE)
    }

    @Test fun logistics() = picture("layers-logistics") {
        open(playtest("level-25"))
        step(200)
        val town = session.map!!.openingFrame
        session.camera = Camera(town.midX, town.midY, 0.2)
        show(MapLayer.LOGISTICS)
    }

    @Test fun access() = picture("layers-access") {
        millbrook()
        show(MapLayer.ACCESS)
    }

    @Test fun noise() = picture("layers-noise") {
        millbrook()
        show(MapLayer.NOISE)
    }

    @Test fun air() = picture("layers-air") {
        millbrook()
        show(MapLayer.AIR)
    }

    @Test fun happiness() = picture("layers-happiness") {
        millbrook()
        show(MapLayer.MOOD)
    }

    @Test fun demand() = picture("layers-demand") {
        millbrook()
        show(MapLayer.DEMAND)
    }

    @Test fun live() = picture("layers-commuting") {
        millbrook()
        show(MapLayer.DEMAND)
        click("Commuting now")
    }

    // A band of the key isolated, then the first match found.
    @Test fun filter() = picture("layers-find-next") {
        millbrook()
        show(MapLayer.ACCESS)
        click("Has route")
        click("Find next")
    }

    // One commute traced on the bus map.
    @Test fun corridor() = picture("layers-corridor") {
        millbrook()
        show(MapLayer.DEMAND)
        click("No link")
        click("Find next")
    }

    @Test fun folded() = picture("layers-folded") {
        millbrook()
        show(MapLayer.USAGE)
        click("Lane usage")
    }

    @Config(qualifiers = "+land")
    @Test fun landscape() = picture("layers-landscape") {
        millbrook()
        show(MapLayer.CONGESTION)
    }

    @Test fun statistics() = picture("statistics") {
        millbrook()
        click("Map layers")
        click("Town statistics")
        waitFor("Average trip time")
    }

    // A reading picked on a chart, read by all six.
    @Test fun reading() = picture("statistics-reading") {
        millbrook()
        click("Map layers")
        click("Town statistics")
        waitFor("Average trip time")
        click("6 h")
        tap(120f, 320f)
    }

    @Config(qualifiers = "+land")
    @Test fun statisticsLandscape() = picture("statistics-landscape") {
        millbrook()
        click("Map layers")
        click("Town statistics")
        waitFor("Average trip time")
    }
}
