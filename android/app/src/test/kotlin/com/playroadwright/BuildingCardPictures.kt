package com.playroadwright

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.overlays.MapLayer
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

// The card of a building in a made-up town, and its letters.
class BuildingCardPictures : Pictures() {
    private val Picture.inspection: Inspection get() = model.inspection

    // Open the card of the building of a model with the most people.
    private fun Picture.building(model: Float) {
        play("day-12")
        val rows = session.map!!.snapshot.buildings.chunked(6).filter { it[3] == model }
        val counts = rows.map { row ->
            inspection.inspect(InspectionRequest.Map(row[0], row[1], 1f))
            settle()
            inspection.inspector.detail?.building?.people?.size ?: -1
        }
        val row = rows[counts.indexOf(counts.max())]
        inspection.inspect(InspectionRequest.Map(row[0], row[1], 1f))
        settle()
        inspection.inspector = inspection.inspector.opened(true)
        settle()
    }

    private fun Picture.people(title: String) {
        click("$title ${inspection.inspector.detail!!.building!!.people.size}")
        settle()
    }

    @Test fun home() = picture("inspect-numbered-home") { building(0f) }

    @Test fun residents() = picture("inspect-numbered-residents") {
        building(0f)
        people("Residents")
    }

    // How many shoppers fit with the staff on site.
    @Test fun shop() = picture("inspect-numbered-shop") { building(3f) }

    @Test fun workers() = picture("inspect-numbered-workers") {
        building(3f)
        people("Workers")
    }

    @Test fun farm() = picture("inspect-numbered-farm") { building(9f) }

    @Test fun reach() = picture("inspect-bus-reach") {
        building(0f)
        model.progress.layers.showLayer(MapLayer.DEMAND)
        waitFor("Estimated bus reach")
    }

    @Test
    @Config(fontScale = 2f)
    fun homeLargestFont() = picture("inspect-numbered-home-largest-font") { building(0f) }

    @Test
    @Config(fontScale = 2f)
    fun residentsLargestFont() = picture("inspect-numbered-residents-largest-font") {
        building(0f)
        inspection.inspector = inspection.inspector.copy(people = true)
        settle()
    }

    @Test
    @Config(qualifiers = "+land")
    fun shopLandscape() = picture("inspect-numbered-shop-landscape") { building(3f) }

    private fun Picture.letter(about: String) {
        play("day-12")
        val letter = inspection.letters.open.first { about in it.said }
        inspection.readMark(LetterMark.Envelope(letter))
        settle()
    }

    private fun Picture.route() {
        letter("noise")
        click("Show freight route")
        settle()
        assertTrue(inspection.inspector.routeOnly)
        find("Show letter")
    }

    // How many reliable trips answer the letter.
    @Test fun driveLetter() = picture("letter-reliable-trips") { letter("drive") }

    @Test
    @Config(fontScale = 2f)
    fun driveLetterLargestFont() = picture("letter-reliable-trips-largest-font") { letter("drive") }

    // A resident with a letter, opened from the list of a home and not from
    // the pin of the letter, also tells their day.
    @Test fun writer() = picture("inspect-numbered-writer") {
        play("day-12")
        val letter = inspection.letters.open.first { "drive" in it.said }
        inspection.inspect(InspectionRequest.Entity(letter.writer))
        settle()
        find(letter.quote)
        find(inspection.inspector.detail!!.frame.note)
    }

    @Test fun noiseLetter() = picture("letter-noise") { letter("noise") }

    // The freight that the letter is about, alone on the map.
    @Test fun freightRoute() = picture("letter-freight-route") { route() }

    @Test
    @Config(qualifiers = "+land")
    fun freightRouteLandscape() = picture("letter-freight-route-landscape") { route() }

    @Test
    @Config(fontScale = 2f)
    fun freightRouteLargestFont() = picture("letter-freight-route-largest-font") { route() }

    @Test fun backToTheLetter() = app {
        route()
        click("Show letter")
        settle()
        assertTrue(inspection.inspector.expanded)
        assertFalse(inspection.inspector.routeOnly)
        find("Show freight route")
    }
}
