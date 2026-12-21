package com.playroadwright

import com.playroadwright.buildings.catalogueTab
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.BuildingTool.Mode
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.buildings.copyWithUnlimitedBuildings
import com.playroadwright.game.buildings.shortName
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.towns.Camera
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.robolectric.annotation.Config

// The building catalogue and the building tool: the empty deck of River
// crossing, an unlimited copy, a site under the finger, a move and a
// removal. The finger touches the map through the session, in metres,
// as the checks do, so a site shows without the finger lifting.
class BuildingPictures : Pictures() {
    // Robolectric keeps the catalogue's last tab from one test to the
    // next, so every picture starts again on Homes.
    @Before fun homes() {
        catalogueTab = 0
    }

    // River crossing starts with no cards.
    @Test fun deck() = picture("buildings-deck") {
        click("Buildings")
        assertEquals(0, catalogueTab)
    }

    @Test
    @Config(qualifiers = "+land")
    fun deckLandscape() = picture("buildings-deck-landscape") {
        click("Buildings")
        assertEquals(0, catalogueTab)
    }

    // A tall phone at the largest font: the sheet takes the whole height,
    // as iOS opens it at its accessibility sizes, so the third home shows
    // whole below the first two.
    @Test
    @Config(qualifiers = "w411dp-h914dp-port-xxhdpi", fontScale = 2f)
    fun deckLargest() = picture("buildings-deck-largest") {
        click("Buildings")
        val home = session.deck.choices.first { it.shortName == "Large home" }
        val (_, card) = find("${home.shortName}, ${home.facts}")
        assertEquals(card.size.height.toFloat(), card.boundsInRoot.height)
    }

    // The copy opens with a small home picked. Its catalogue has no deck.
    @Test fun unlimited() = picture("buildings-unlimited") {
        unlimited()
        click("Small home")
        click("Shops")
    }

    // A narrow phone at the largest font: the tab names fit and the card
    // names keep their words whole.
    @Test
    @Config(qualifiers = "w320dp-h640dp-port-xhdpi", fontScale = 2f)
    fun narrow() = picture("buildings-narrow") {
        unlimited()
        click("Small home")
        click("Production")
    }

    // A home beside the street, with the office whose air would reach it.
    @Test fun site() = picture("buildings-site") {
        unlimited()
        touch(Point(350.0, 345.0))
        assertTrue(tool.site?.sources?.isNotEmpty() == true)
    }

    // A home in the river is refused.
    @Test fun blocked() = picture("buildings-blocked") {
        unlimited()
        touch(Point(250.0, 400.0))
        assertEquals(false, tool.site?.allowed)
    }

    // A shop reaches the homes around it. The circle shows how far.
    @Test fun reach() = picture("buildings-reach") {
        unlimited()
        session.buildings(Mode.Place(3u))
        touch(Point(150.0, 470.0))
        assertTrue((tool.site?.reach ?: 0f) > 0f)
    }

    // Move: the home picked, and where it would go.
    @Test fun move() = picture("buildings-move") {
        placeHome()
        click("Small home")
        click("Move")
        touch(HOME, ended = true)
        touch(Point(150.0, 470.0))
        assertNotNull(tool.selection)
    }

    // Remove: the home in red, and what removing it costs.
    @Test fun remove() = picture("buildings-remove") {
        placeHome()
        click("Small home")
        click("Remove")
        touch(HOME, ended = true)
        assertNotNull(tool.selection)
    }

    // The catalogue opens on the tab the player saw last, even after the
    // tool closed, as on iOS. Farm shows only on Production.
    @Test fun `the catalogue keeps its tab`() = app {
        unlimited()
        val farm = card("Farm")
        click("Small home")
        click("Production")
        click("Close catalogue")
        click("Done")
        click("Buildings")
        click(farm)
        val mode = tool.mode as Mode.Place
        assertEquals(3u, session.deck.choices[mode.model.toInt()].kind)
    }

    // A copy with unlimited buildings starts again on Homes.
    @Test fun `the copy opens the catalogue on homes`() = app {
        click("Buildings")
        click("Production")
        click("Copy with unlimited buildings")
        settle()
        click("Small home")
        click(card("Medium home"))
        assertEquals(Mode.Place(1u), tool.mode)
    }

    // TalkBack hears a card's name with all its facts, not only the
    // summary on the card.
    @Test fun `a card tells TalkBack all its facts`() = app {
        unlimited()
        val farm = session.deck.choices.first { it.kind == 3u }
        click("Small home")
        click("Production")
        click(card(farm.shortName))
        assertEquals(Mode.Place(farm.model), tool.mode)
    }

    // TalkBack hears the red button as Confirm removal only. The word
    // Remove is then the name in the bar alone, which opens the catalogue.
    @Test fun `the confirm button is read as confirm removal`() = app {
        placeHome()
        click("Small home")
        click("Remove")
        touch(HOME, ended = true)
        val count = session.map!!.lots.size
        click("Remove")
        click("Close catalogue")
        click("Confirm removal")
        settle()
        assertEquals(count - 1, session.map!!.lots.size)
    }

    private val Picture.tool: BuildingTool get() = session.tool as BuildingTool

    // What a card of the catalogue says to TalkBack. The card hides its
    // own words, so a test finds it by this.
    private fun Picture.card(name: String) = session.deck.choices.first { it.shortName == name }.let { "$name, ${it.facts}" }

    private fun Picture.unlimited() {
        session.copyWithUnlimitedBuildings()
        settle()
        session.camera = Camera(230.0, 420.0, 1.3)
        settle()
    }

    private fun Picture.placeHome() {
        unlimited()
        touch(HOME, ended = true)
        assertEquals(Mode.Place(0u), tool.mode)
    }

    private fun Picture.touch(point: Point, ended: Boolean = false) {
        session.touch(Stroke(point, session.camera!!.zoom), ended)
        settle()
    }

    private companion object {
        val HOME = Point(150.0, 405.0)
    }
}
