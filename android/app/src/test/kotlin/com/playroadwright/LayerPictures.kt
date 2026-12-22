package com.playroadwright

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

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
        Picture.run("\"$text\" to show") { runCatching { find(text) }.isSuccess }
        settle()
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

    // The links of one building say what they carry.
    @Test fun ownFreight() = picture("layers-freight-of-one") {
        open(playtest("level-25"))
        step(200)
        show(MapLayer.LOGISTICS)
        val shop = session.map!!.lots.first { lot ->
            model.inspection.inspect(InspectionRequest.Building(lot.plot.x, lot.plot.y))
            settle()
            layers.overlay!!.captions.count { it != null } > 1
        }.plot
        session.camera = Camera(shop.x.toDouble(), shop.y.toDouble() + 60, 0.8)
        settle()
    }

    // The worst junctions, each with its number.
    @Test fun lostTime() = picture("lost-time-rings") {
        open(playtest("level-18"))
        step(2000)
        model.progress.daily = null
        val worst = model.study.marks.rings.first()
        session.camera = Camera(worst.x.toDouble(), worst.y.toDouble(), 0.9)
        settle()
    }

    // What drivers think of a road that was just built.
    @Test fun roadNotes() = picture("road-notes") {
        play("level-3")
        val road = session.map!!.roads.first().line
        session.camera = Camera(road[0] - 40.0, road[1] + 70.0, 1.5)
        session.street()
        for ((x, y) in listOf(0 to 0, -80 to 140)) {
            session.touch(Stroke(Point(road[0].toDouble() + x, road[1].toDouble() + y), 1.0), ended = true)
        }
        settle()
        session.stopDrawing()
        settle()
    }

    @Test fun access() = picture("layers-access") {
        millbrook()
        show(MapLayer.ACCESS)
    }

    @Test fun noise() = picture("layers-noise") {
        millbrook()
        show(MapLayer.NOISE)
    }

    // The plots of one band, in place of the field.
    @Test fun noisyPlots() = picture("layers-noise-plots") {
        millbrook()
        show(MapLayer.NOISE)
        click("≥10%")
    }

    // The noise of a factory in a made-up town.
    @Test fun noiseNear() = picture("layers-noise-near") {
        open(playtest("level-25"))
        step(1000)
        val loud = session.map!!.lots.first { it.plot.model == 12u }.plot
        session.camera = Camera(loud.x.toDouble(), loud.y.toDouble(), 1.4)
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

    // On a narrow phone the key wraps beside its buttons rather than end
    // in dots.
    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun filterNarrow() = picture("layers-find-next-narrow") {
        millbrook()
        show(MapLayer.ACCESS)
        click("Has route")
        click("Find next")
        assertWhole("Trip access · Has route")
        assertWhole("Routes for needed trips · 40 plots")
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
        click("Statistics")
        waitFor("Average trip time")
    }

    // A reading picked on a chart, read by all six.
    @Test fun reading() = picture("statistics-reading") {
        millbrook()
        click("Map layers")
        click("Statistics")
        waitFor("Average trip time")
        click("6 h")
        tap(120f, 320f)
    }

    @Config(qualifiers = "+land")
    @Test fun statisticsLandscape() = picture("statistics-landscape") {
        millbrook()
        click("Map layers")
        click("Statistics")
        waitFor("Average trip time")
    }

    // A layer picked in the statistics of the menu's overview shows on the
    // map, and the menu closes behind both sheets, as on iOS.
    @Test fun statisticsFromOverview() = app {
        millbrook()
        click("Menu")
        click("Town overview")
        waitFor("Statistics")
        scrollTo("Statistics")
        click("Statistics")
        waitFor("Average trip time")
        leavesForFlow("Traffic flow")
    }

    // The queue's Lane delay, in the overview from the menu, shows the
    // traffic flow around the queue and closes the menu, as on iOS. The
    // level 18 playtest has a queue at the west end of town after a day
    // and a half.
    @Test fun laneDelay() = picture("layers-lane-delay") {
        open(playtest("level-18"))
        step(1800)
        model.progress.daily = null
        click("Menu")
        click("Town overview")
        waitFor("Lane delay")
        leavesForFlow("Lane delay")
    }

    // Tap `label` in a sheet over the menu. The traffic flow must show,
    // with the sheets and the menu closed.
    private fun Picture.leavesForFlow(label: String) {
        scrollTo(label)
        click(label)
        assertEquals(MapLayer.FLOW, layers.overlay?.layer)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    // Drag the sheet up until `label` comes into sight. A slow drag, so the
    // sheet does not fling past it.
    private fun Picture.scrollTo(label: String) {
        repeat(10) {
            if (!find(label).second.boundsInRoot.isEmpty) return
            drag(200f, 600f, 200f, 300f, steps = 30)
        }
    }
}
