package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.statistics.ReadingWindow
import com.playroadwright.game.towns.Town
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

// Ports ios/SurveyCheck.swift. The Swift check also paints each match
// that Find next shows and finds some colour, which needs Android's
// canvas: the app's OverlayDrawingCheck does that part. Here every marker
// of a commute must still fall inside the screen that Find next shows.
class SurveyCheck {
    // Compare a busy morning with the browser, including an active bus line.
    @Test
    fun checkSurvey() {
        val file = File(System.getProperty("roadwright.town") + ".bus")
        check(file.exists()) { "Run scripts/android.sh first. It writes $file." }
        val game = Town.open(UUID.randomUUID(), file.readBytes()).game
        game.advance(2000u)
        val before = game.save()
        val map = MapPaths(game.map())
        val result = LinkedHashMap<String, JsonElement>()
        for (layer in listOf(
            MapLayer.ACCESS, MapLayer.NOISE, MapLayer.AIR, MapLayer.MOOD, MapLayer.DEMAND, MapLayer.LIVE,
            MapLayer.LOGISTICS,
        )) {
            var overlay = TrafficOverlay.read(game, layer, map, previous = null, filter = null, size = 100.0)
            val survey = overlay.survey
            result[layer.name.lowercase()] = if (survey != null) {
                JsonArray(listOf(numbers(survey.counts), numbers(survey.corridors.map { it.count })))
            } else {
                numbers(overlay.groups)
            }
            val band = overlay.counts.indexOfLast { it > 0 }
            if (band < 0) continue
            overlay = TrafficOverlay.read(game, layer, map, previous = overlay, filter = band, size = 100.0)
            for ((width, height) in listOf(350.0 to 600.0, 600.0 to 180.0)) {
                val (next, focus) = assertNotNull(overlay.findNext(width, height, 1.0))
                overlay = next
                assertEquals(band, overlay.groups[overlay.selected!!])
                val screen = Bounds(
                    focus.x - width / 2 / focus.zoom, focus.y - height / 2 / focus.zoom,
                    focus.x + width / 2 / focus.zoom, focus.y + height / 2 / focus.zoom)
                overlay.survey?.let { found ->
                    for (marker in found.corridors[overlay.selected!!].members.values) {
                        assertTrue(screen.contains(marker.at))
                    }
                }
            }
        }
        val history = game.statistics()
        result["history"] = JsonArray(history.map {
            JsonArray(listOf(
                JsonPrimitive(it.clock), JsonPrimitive(it.trips), JsonPrimitive(it.queues.toLong()),
                JsonPrimitive(it.money), JsonPrimitive(it.happiness), JsonPrimitive(it.people.toLong()),
                JsonPrimitive(it.vehicles.toLong()),
            ))
        })
        for (hours in listOf(6, 12, 24)) {
            val window = ReadingWindow(history, hours, selection = null)
            assertEquals(minOf(history.size, 2 * hours + 1), window.samples.size)
            assertTrue(window.index == window.last && window.fraction == 1.0)
            assertTrue(window.nearest(-1.0) == 0 && window.nearest(2.0) == window.last)
            assertEquals(window.last / 2, window.nearest(0.5))
        }
        assertContentEquals(before, game.save())
        output(".survey").writeText(JsonObject(result).toString())
    }

    private fun numbers(values: List<Int>) = JsonArray(values.map { JsonPrimitive(it) })
}
