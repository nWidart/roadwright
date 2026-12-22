package com.playroadwright

import com.playroadwright.game.Source
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.nextLetter
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.roads.RoadRemovalTool
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.TownStore
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.StreetShape

// The card of what the player tapped, what it draws on the map, and the
// resident letters.
class InspectionPictures : Pictures() {
    private val Picture.inspection: Inspection get() = model.inspection

    // River crossing with its bridge, when the first car has just reached
    // it, as in the Swift check. Earlier traffic is freight.
    private fun Picture.bridged() {
        val store = TownStore(Files.createTempDirectory("roadwright").toFile())
        val town = store.add(File(System.getProperty("roadwright.assets"), "River.json").readBytes())
        val bridge = town.game.previewStreet(130f, 400f, 370f, 400f, 12f, StreetShape.Straight)!!
        assertTrue(town.game.buildStreet(bridge.id))
        town.game.advance(449u)
        open(town.export())
        store.directory.deleteRecursively()
        session.camera = Camera(215.0, 360.0, 1.6)
    }

    private fun Picture.pick(x: Float, y: Float) {
        inspection.inspect(InspectionRequest.Map(x, y, 16f))
        settle()
        assertNotNull(inspection.inspector.detail)
    }

    // Demolish on a home's card opens the bulldozer with the home picked
    // in red, waiting for Remove.
    @Test fun demolishFromCard() = picture("removal-building") {
        bridged()
        pick(115f, 305f)
        click("Demolish this building")
        settle()
        assertTrue(session.tool is RoadRemovalTool)
        find("Confirm building removal")
    }

    // Cancel in the bulldozer gives the card back.
    @Test fun demolishCancelled() = app {
        bridged()
        pick(115f, 305f)
        val home = inspection.inspector.detail!!.building!!.id
        click("Demolish this building")
        click("Cancel")
        settle()
        assertTrue(session.tool == null && inspection.inspector.detail?.building?.id == home)
    }

    // Move on a home's card opens the building tool with the home picked.
    @Test fun moveFromCard() = picture("move-from-card") {
        bridged()
        pick(115f, 305f)
        click("Move this building")
        settle()
        assertTrue(session.tool is BuildingTool)
    }

    // A tap on the bridge shows the road, its lanes and its traffic.
    @Test fun inspectRoad() = picture("inspect-road") {
        bridged()
        pick(250f, 400f)
    }

    // A home shows its needs, and lines to where its people work. A tap
    // on the title opens the details.
    @Test fun inspectHome() = picture("inspect-home") {
        bridged()
        pick(115f, 305f)
        click("Small residential")
    }

    @Test fun inspectResidents() = picture("inspect-residents") {
        bridged()
        pick(115f, 305f)
        click("Small residential")
        click("Residents ${inspection.inspector.detail!!.building!!.people.size}")
    }

    // A resident: the route ahead, the usual way and rings at home and
    // work. Back returns to the home.
    @Test fun inspectResident() = picture("inspect-resident") {
        bridged()
        pick(115f, 305f)
        inspection.inspectPerson(inspection.inspector.detail!!.building!!.people.first().id)
        settle()
    }

    // The first car on the bridge, followed. The card folds away.
    @Test fun inspectFollow() = picture("inspect-follow") {
        follow()
    }

    // On a phone on its side the card keeps to the right.
    @Test
    @Config(qualifiers = "+land")
    fun inspectFollowLandscape() = picture("inspect-follow-landscape") {
        follow()
    }

    private fun Picture.follow() {
        bridged()
        val positions = session.status!!.positions
        val i = (0 until positions.size step 5).first { positions[it + 4] == 0f }
        pick(positions[i], positions[i + 1])
        click("Follow")
        assertTrue(inspection.inspector.following)
        step(20)
    }

    // A town with as many letters open as it can have. An envelope marks
    // the slow part of each writer's drive.
    @Test fun letterPins() = picture("letter-pins") {
        open(letterTown("full"))
    }

    // A tap on an envelope opens the writer's letter. The writer's
    // envelope turns yellow.
    @Test fun letterCard() = picture("letter-card") {
        open(letterTown("full"))
        inspection.nextLetter()
        settle()
        assertNotNull(inspection.inspector.letterWriter)
    }

    // The town overview from the menu links to the next letter. A tap on
    // it shows the letter and closes the sheet and the menu, as on iOS.
    @Test fun overviewLetters() = app {
        open(letterTown("full"))
        click("Menu")
        click("Town overview")
        val count = inspection.letters.open.size
        waitFor("$count letters")
        scrollTo("$count letters")
        take("overview-letters")
        click("$count letters")
        settle()
        assertNotNull(inspection.inspector.letterWriter)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    // An answered letter leaves a heart at home with the thanks.
    @Test fun letterThanks() = picture("letter-thanks") {
        open(letterTown("nearly"))
        step(200)
        // A town opened again shows no payout over the heart, which would
        // otherwise come and go by the clock.
        session.save()
        session.load(Source.Resume)
        settle()
        val heart = inspection.letters.thanks.single()
        inspection.readMark(LetterMark.Heart(heart))
        settle()
        assertEquals(heart, inspection.letters.reading)
    }

    // The towns that scripts/android.sh has the web game write beside River
    // crossing, one folder up from the assets.
    private fun letterTown(name: String): ByteArray {
        val file = File(System.getProperty("roadwright.assets")).resolveSibling("Placed.json.letters")
        return JSONObject(file.readText()).getString(name).encodeToByteArray()
    }
}
