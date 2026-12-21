package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.DemandSurvey
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.street
import com.playroadwright.game.statistics.HistoryPlot
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import kotlin.math.nextDown
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.serialization.json.Json

// Ports ios/OverlayCheck.swift. The Swift check also paints the first
// road at both zoom limits, which needs Android's canvas: the app's
// OverlayDrawingCheck does that part.
class OverlayCheck {
    @Test
    fun checkOverlays() = checking {
        // The web round trip checks each boundary and colour against the browser.
        val scales = mutableMapOf<String, List<List<Double>>>()
        for ((name, layer) in listOf(
            "congestion" to MapLayer.CONGESTION, "traffic" to MapLayer.FLOW, "usage" to MapLayer.USAGE,
            "logistics" to MapLayer.LOGISTICS, "access" to MapLayer.ACCESS, "noise" to MapLayer.NOISE,
            "air" to MapLayer.AIR, "mood" to MapLayer.MOOD, "demand" to MapLayer.DEMAND, "live" to MapLayer.LIVE,
        )) {
            val scale = layer.scale
            scales[name] = scale.bands.map { listOf(it.lower.toDouble(), it.rgb.toDouble()) }
            for ((index, band) in scale.bands.withIndex()) {
                assertEquals(index, scale.group(band.lower))
                if (index > 0) assertEquals(index - 1, scale.group(band.lower.nextDown()))
            }
        }
        output(".layers.json").writeText(Json.encodeToString(scales))

        assertEquals(-1, MapLayer.MOOD.scale.group(-1f))
        assertEquals(listOf(0, 1, 2, 3), listOf(-1f, 0f, 0.0001f, 0.1f).map(MapLayer.NOISE.scale::group))
        val lots = listOf(1f, 1f, 0f, 0f, 10f, 10f, 4f, 3f, 0f, 0f, 10f, 10f, 210f, 12f, 0f, 1f, 10f, 10f)
        val workers = listOf(0, 2, 2, -1, 0, 2, 0, 2, 1, 2, 0, 0, 1, 2, 0, 1)
        val reach = DemandSurvey(lots, workers, live = false, size = 250.0, filter = null)
        assertTrue(reach.counts == listOf(3, 0, 1) && reach.markers.size == 2)
        assertEquals(listOf(3, 1), reach.corridors.map { it.count })
        assertTrue(reach.corridors[0].members.size == 3 && reach.markers.all { it.band == 0 })
        val changed = workers.toMutableList()
        changed[3] = 2
        assertTrue(reach.matches(changed, live = false) && !reach.matches(changed, live = true))
        changed[2] = 1
        assertTrue(!reach.matches(changed, live = false))
        assertTrue(MapLayer.USAGE.needsRefresh(4u, 5u))
        assertTrue(!MapLayer.LIVE.needsRefresh(4u, 5u))
        assertTrue(MapLayer.LIVE.needsRefresh(9u, 12u))
        val now = DemandSurvey(lots, workers, live = true, size = 0.0, filter = 2)
        assertTrue(now.counts == listOf(1, 1, 1) && now.markers.size == 2)
        assertTrue(now.markers.all { it.count == 1 && it.band == 2 })
        val graph = HistoryPlot(listOf(null, 2.0, null, 2.0))
        assertEquals(listOf(1, 1), graph.lines.map { it.size })
        assertEquals(Point(1.0, 0.5), graph.lines.last().last())
        assertTrue(HistoryPlot(listOf(null)).lines.isEmpty())
        assertEquals(listOf(listOf(Point(0.0, 1.0), Point(1.0, 0.0))), HistoryPlot(listOf(2.0, 4.0)).lines)

        val store = store("Overlays")
        val town = store.add(river)
        val session = session(store)
        val layers = MapLayers(session)
        session.load(Source.Resume)
        session.settle()
        assertNull(layers.overlay)
        layers.showLayer(MapLayer.CONGESTION)
        session.settle()
        val roads = layers.overlay!!
        assertEquals(listOf(0, 0), roads.groups)
        assertContentEquals(session.map!!.roads.first().line, roads.geometry.lines.first().points)
        assertEquals(session.map!!.roads[0].width.toDouble(), roads.geometry.lines[0].width)
        val line = roads.geometry.lines[0]
        assertEquals(line.width, line.strokeWidth(8.0))
        assertEquals(25.0, line.strokeWidth(0.1))
        layers.filterLayer(0)
        layers.findNext(350.0, 600.0)
        session.settle()
        assertTrue(layers.overlay?.selected == 0 && session.camera != town.camera)
        layers.findNext(600.0, 220.0)
        session.settle()
        assertEquals(1, layers.overlay?.selected)
        layers.findNext(600.0, 220.0)
        session.settle()
        assertEquals(0, layers.overlay?.selected)
        layers.filterLayer(1)
        layers.findNext(350.0, 600.0)
        session.settle()
        assertTrue(layers.overlay?.selected == null && layers.overlay?.filter == 1)
        for (layer in listOf(
            MapLayer.NOISE, MapLayer.AIR, MapLayer.ACCESS, MapLayer.MOOD, MapLayer.LOGISTICS, MapLayer.DEMAND,
            MapLayer.LIVE,
        )) {
            layers.showLayer(layer)
            session.settle()
            val map = layers.overlay!!
            assertTrue(map.layer == layer && map.filter == null)
            if (layer == MapLayer.ACCESS) assertEquals(session.map!!.snapshot.buildings.size / 6, map.groups.size)
        }
        layers.showLayer(MapLayer.FLOW)
        layers.showLayer(MapLayer.USAGE)
        session.settle()
        val lanes = layers.overlay!!
        assertTrue(lanes.layer == MapLayer.USAGE && lanes.groups == listOf(0, 0, 0, 0))
        assertTrue(!lanes.geometry.lines[0].points.contentEquals(lanes.geometry.lines[1].points))
        assertTrue(session.saved && !session.canUndo)

        session.street()
        for (x in listOf(130.0, 370.0)) {
            session.touch(Stroke(Point(x, 400.0), 1.05), ended = true)
        }
        session.settle()
        session.stopDrawing()
        val bridge = layers.overlay!!
        assertTrue(bridge.groups.size == 10 && bridge.geometry.lines.size == 10)
        session.undo()
        session.settle()
        assertEquals(lanes.groups, layers.overlay?.groups)
        session.redo()
        session.settle()
        assertEquals(bridge.groups, layers.overlay?.groups)

        val geometry = layers.overlay!!.geometry
        session.playing = true
        session.play { deadline ->
            val tick = session.status!!.tick
            if (tick >= 100uL) {
                session.playing = false
            } else if (tick >= 50uL && session.speed == Playback.Speed.NORMAL) {
                session.play(Playback.Speed.FASTEST)
            }
            deadline + 125.milliseconds
        }
        session.settle()
        assertTrue(session.speed == Playback.Speed.FASTEST && session.status!!.tick == 100uL)
        val live = layers.overlay!!
        assertSame(geometry, live.geometry)
        assertTrue(live.groups.contains(1) && session.saved)
        val saved = assertNotNull(store.resume())
        assertEquals(
            saved.game.trafficValues(uniffi.roadwright_native.TrafficLayer.USAGE).map(MapLayer.USAGE.scale::group),
            live.groups)
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Empty"))
        session.settle()
        assertTrue(layers.overlay?.groups == emptyList<Int>() && layers.overlay?.geometry?.lines?.isEmpty() == true)
        session.load(Source.Open(town.id))
        session.settle()
        assertEquals(live.groups, layers.overlay?.groups)
        assertNotSame(geometry, layers.overlay?.geometry)
        layers.showLayer(null)
        session.save()
        session.settle()
        val reopened = assertNotNull(store.resume())
        assertTrue(layers.overlay == null && session.error == null)
        assertContentEquals(saved.game.save(), reopened.game.save())
    }
}
