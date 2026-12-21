package com.playroadwright.game

import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.Status

// The layer is drawn over the map, so a reading must always belong to the
// map that shows. These checks catch the moments the two could part: an
// Undo during play, and a new map after an edit or a load.
class LayerTimingCheck {
    // How many roads the congestion layer reads, against how many the map
    // shows, or null when they agree.
    private fun MapLayers.mismatch(): String? {
        val reading = overlay ?: return null
        val roads = session.map?.roads?.size ?: return null
        val lines = reading.geometry.lines.size
        if (lines == roads && reading.groups.size == roads) return null
        return "$lines lines and ${reading.groups.size} readings over $roads roads"
    }

    @Test
    fun undoDuringPlayKeepsTheLayerOnItsMap() = checking {
        val store = store("LayerTiming")
        store.add(river)
        val session = session(store)
        val layers = MapLayers(session)
        // Whenever a new status shows, the layer must already fit its map.
        val seen = mutableListOf<String>()
        session.watch(object : Session.Watcher {
            override fun shown(previous: Status?, status: Status) {
                layers.mismatch()?.let { seen += "shown: $it" }
            }
        })
        session.load(Source.Resume)
        session.settle()
        layers.showLayer(MapLayer.CONGESTION)
        session.settle()
        session.enqueue { session.commit { it.buildBridge() } }
        session.settle()
        assertEquals(null, layers.mismatch())

        // Undo during play stops the clock, and on the next frame the
        // screen asks for a reading of the paused town. That ask lands
        // behind the Undo in the queue. Whatever runs after it must see a
        // reading that fits the map.
        session.playing = true
        session.undo()
        layers.clockStopped()
        session.enqueue { layers.mismatch()?.let { seen += "after the pause: $it" } }
        session.settle()
        session.redo()
        session.settle()

        // Opening another town shows its map with a fitting reading too.
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Empty"))
        session.settle()
        assertTrue(seen.isEmpty(), seen.joinToString("; "))
        assertEquals(null, layers.mismatch())
    }

    // A reading that fails drops the layer, as on iOS, whichever way it
    // was asked for. The old reading must never stay on the map as if it
    // were current.
    @Test
    fun aFailedReadingDropsTheLayer() = checking {
        val store = store("LayerFailure")
        store.add(river)
        val session = session(store)
        var failNext = false
        val layers = MapLayers(session)
        layers.reading = { game, layer, map, previous, filter, size ->
            if (failNext) {
                failNext = false
                error("The layer could not be read")
            }
            TrafficOverlay.read(game, layer, map, previous, filter, size)
        }
        // Watched after the layers, so this sees what the map shows while
        // the next status waits to show.
        var watching = false
        var droppedEarly = false
        session.watch(object : Session.Watcher {
            override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
                if (watching && layers.overlay == null) droppedEarly = true
            }
        })
        session.load(Source.Resume)
        session.settle()
        val ways = listOf<Pair<String, () -> Unit>>(
            "showLayer" to { layers.showLayer(MapLayer.FLOW) },
            "filterLayer" to { layers.filterLayer(0) },
            "clockStopped" to { layers.clockStopped() },
            "updateOverlayZoom" to { layers.updateOverlayZoom(0.3) },
            // The new status of an edit, of a paused step and of a new
            // town: each drops the layer as it shows, not before.
            "showing after an edit" to { session.enqueue { session.commit { it.buildBridge() } } },
            "showing after a step" to { session.step(1) },
            "showing a new town" to { session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Empty")) },
        )
        for ((name, ask) in ways) {
            layers.updateOverlayZoom(1.0)
            layers.showLayer(MapLayer.DEMAND)
            session.settle()
            assertNotNull(layers.overlay, name)
            failNext = true
            watching = true
            ask()
            session.waitForInput()
            watching = false
            assertFalse(droppedEarly, "$name dropped the layer before its status showed")
            assertNull(layers.overlay, name)
            assertEquals("The layer could not be read", session.error, name)
            session.error = null
        }
    }

    // A reading from another map lends nothing to the next: not its
    // shapes, nor its survey, which hold the roads and plots of that map.
    @Test
    fun aReadingFromAnotherMapIsNotReused() {
        val game = Town.open(UUID.randomUUID(), river).game
        val before = MapPaths(game.map())
        assertTrue(game.buildBridge())
        val after = MapPaths(game.map())
        assertTrue(after.roads.size > before.roads.size)
        for (layer in listOf(MapLayer.CONGESTION, MapLayer.DEMAND)) {
            val old = TrafficOverlay.read(game, layer, before, previous = null, filter = null, size = 100.0)
            val next = TrafficOverlay.read(game, layer, after, previous = old, filter = null, size = 100.0)
            assertTrue(next.geometry.map === after, layer.name)
            if (layer == MapLayer.CONGESTION) assertEquals(after.roads.size, next.geometry.lines.size)
        }
    }
}
