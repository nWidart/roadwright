package com.playroadwright.game

import androidx.compose.runtime.snapshots.Snapshot
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.available
import com.playroadwright.game.buildings.buildingMode
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.buildings.choices
import com.playroadwright.game.buildings.copyWithUnlimitedBuildings
import com.playroadwright.game.buildings.removeSelected
import com.playroadwright.game.buildings.selection
import com.playroadwright.game.buildings.shortName
import com.playroadwright.game.buildings.site
import com.playroadwright.game.buildings.sourceLines
import com.playroadwright.game.buildings.summary
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Magnifier
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.world
import com.playroadwright.game.map.zoomed
import com.playroadwright.game.roads.RoadPin
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.allTools
import com.playroadwright.game.roads.options
import com.playroadwright.game.roads.paired
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownError.Reason
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.suggestedName
import com.playroadwright.game.towns.text
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import uniffi.roadwright_native.StreetShape

// Ports ios/Check.swift: the town file, the stroke, the magnifier, the
// road tools and the building tool. The junction cases come with their
// tools.
class Check {
    @Test
    fun main() = checking {
        val store = TownStore(root)
        val town = store.add(river)
        assertEquals(Camera(250.0, 400.0, 1.05), town.camera)
        val drawing = MapPaths(town.game.map())
        assertEquals(2, drawing.roads.size)
        assertTrue(drawing.terrain.first().kind == 3 && drawing.terrain.last().kind == 2)
        val camera = town.camera!!
        val middle = Point(201.0, 437.0)
        val touch = Point(75.0, 437.0)
        val point = camera.world(touch, middle)
        assertEquals(Point(130.0, 400.0), point)
        val zoomed = camera.zoomed(2.0, touch, middle)
        assertEquals(point, zoomed.world(touch, middle))
        // The map extends under the camera cutout and the toolbar. The loupe must not.
        val portrait = Bounds.of(0.0, 59.0, 430.0, 728.0)
        val landscape = Bounds.of(59.0, 0.0, 814.0, 290.0)
        val compact = Bounds.of(0.0, 0.0, 568.0, 206.0)
        for (area in listOf(portrait, landscape, compact)) {
            var x = area.minX - 60
            while (x <= area.maxX + 60) {
                var y = area.minY - 40
                while (y <= area.maxY + 100) {
                    val finger = Point(x, y)
                    val lens = Magnifier(finger, area)
                    assertTrue(lens.frame.width in 120.0..168.0 && lens.frame.width == lens.frame.height)
                    assertTrue(area.inset(8.0, 8.0).contains(lens.frame))
                    assertFalse(lens.frame.inset(-36.0, -36.0).contains(finger))
                    y += 4
                }
                x += 4
            }
        }
        // The lens should clear the road even when both ends are outside it.
        val tip = Point(215.0, 430.0)
        val large = Magnifier(tip, portrait)
        assertTrue(large.frame.width == 168.0 && large.center.y < tip.y)
        val vertical = listOf(Point(215.0, 80.0), tip)
        val clear = Magnifier(tip, portrait, avoiding = listOf(vertical))
        assertFalse(clear.frame.contains(large.center))
        val nearTop = Point(215.0, 245.0)
        val small = Magnifier(nearTop, portrait, previous = large.side)
        assertTrue(small.center.y < nearTop.y && small.frame.width == 136.0)
        val blocked = Magnifier(tip, portrait, avoiding = listOf(
            listOf(Point(215.0, 80.0), Point(215.0, 770.0)),
            listOf(Point(0.0, 430.0), Point(430.0, 430.0)),
        ))
        assertEquals(120.0, blocked.frame.width)
        // A little thumb motion still counts as a tap. A bowed stroke
        // from the pin works even when no street leads into it yet.
        val origin = Point(0.0, 0.0)
        for (zoom in listOf(0.5, 2.0)) {
            var trace = Stroke(origin, zoom).moved(Point(4 / zoom, 1 / zoom))
            assertEquals(StreetShape.Straight, trace.shape(origin))
            trace = trace.moved(Point(50 / zoom, 20 / zoom)).moved(Point(100 / zoom, 0.0))
            assertEquals(StreetShape.Bend((50 / zoom).toFloat(), (40 / zoom).toFloat()), trace.shape(origin))

            // The stroke crosses halfway between samples. A point 50 pt
            // from the pin can still be well short of that crossing.
            val bow = Stroke(origin, zoom).moved(Point(30 / zoom, 40 / zoom)).moved(Point(70 / zoom, 60 / zoom))
                .moved(Point(100 / zoom, 0.0))
            assertEquals(StreetShape.Bend((50 / zoom).toFloat(), (100 / zoom).toFloat()), bow.shape(origin))
            assertEquals(StreetShape.Follow, bow.shape(origin, holdRadius = true))
        }
        assertTrue(town.game.buildBridge())
        store.save(town)

        val build = store("Build")
        val session = session(build)
        session.load(Source.Import(river))
        session.settle()
        assertEquals(3000, session.status?.budget)
        assertTrue(session.saved && !session.canUndo && session.map != null)
        session.street()
        val left = Point(137.0, 400.0)
        val right = Point(370.0, 400.0)
        fun tap(p: Point) = session.touch(Stroke(p, 1.05), ended = true)
        tap(Point(250.0, 400.0))
        session.settle()
        assertTrue(session.start == null && session.status?.budget == 3000)
        val bridgeSession = session(store("DragBridge"))
        bridgeSession.load(Source.Import(river))
        bridgeSession.settle()
        bridgeSession.street()
        val bridge = Stroke(left, 1.05).moved(right)
        bridgeSession.touch(bridge, ended = false)
        bridgeSession.settle()
        assertTrue(bridgeSession.preview?.cost == 240 && bridgeSession.preview?.snapped == true)
        bridgeSession.touch(bridge, ended = true)
        bridgeSession.settle()
        assertTrue(bridgeSession.start == right && bridgeSession.status?.budget == 2760)
        bridgeSession.undo()
        bridgeSession.clearStart()
        bridgeSession.settle()
        assertTrue(bridgeSession.start == null && !bridgeSession.canUndo)
        // Release both taps before the first snap has come back from Rust.
        tap(left)
        tap(right)
        session.settle()
        assertTrue(session.status?.budget == 2760 && session.saved)
        assertTrue(session.start == right && session.drawing && session.canUndo)
        assertTrue(session.options.continuing && session.options.pinKind == RoadPin.Kind.JOINED)
        session.export(session.slots[0].id)
        session.settle()
        val exported = Town.open(UUID.randomUUID(), session.document!!)
        assertContentEquals(town.game.save(), exported.game.save())

        // Undo and redo each save their own state.
        session.notice = "Tap a highlighted junction"
        session.undo()
        session.settle()
        assertTrue(session.status?.budget == 3000 && !session.canUndo && session.canRedo)
        assertTrue(session.saved && session.notice == null)
        assertEquals(3000, build.resume()!!.game.advance(0u).budget)
        session.undo()
        session.settle()
        assertEquals(3000, session.status?.budget)
        session.redo()
        session.settle()
        assertTrue(session.status?.budget == 2760 && session.canUndo && !session.canRedo)
        // Undo and redo each move the road revision on, so the bytes differ from a first build.
        assertEquals(2760, build.resume()!!.game.advance(0u).budget)

        // The Swift check takes the bridge away again through its junction
        // edits, outside the street tool. Undo stands in for them.
        session.stopDrawing()
        session.undo()
        session.settle()
        assertTrue(session.status?.budget == 3000 && !session.canUndo)
        session.street()
        tap(left)
        tap(right)
        session.settle()
        tap(right)
        session.settle()
        assertTrue(session.start == null && session.drawing && session.canUndo)
        // The Swift check opens the menu here. Android has none yet.
        session.stopDrawing()
        session.undo()
        session.settle()
        assertTrue(session.tool == null && session.status?.budget == 3000)
        session.street()
        tap(left)
        session.settle()
        assertEquals(point, session.start)
        val bend = Stroke(Point(250.0, 325.0), 1.05).moved(right)
        session.touch(bend, ended = false)
        session.settle()
        val curve = session.preview!!
        assertTrue(curve.allowed && curve.cost > 240 && session.status?.budget == 3000)
        session.cancelTouch()
        session.settle()
        assertTrue(session.preview == null && session.start == point && !session.canUndo)
        // A burst of motion should only publish the latest preview. A
        // release must still use the final touch, even before a redraw.
        var updates = 0
        val observation = Snapshot.registerGlobalWriteObserver { updates += 1 }
        for (x in 200..300) session.touch(bend.moved(Point(x.toDouble(), 380.0)), ended = false)
        session.settle()
        observation.dispose()
        assertTrue(updates <= 2 && session.preview?.line?.last() == 380f)
        session.touch(Stroke(left, 1.0), ended = false)
        session.touch(bend, ended = true)
        session.settle()
        assertTrue(session.preview == null && session.corner == null)
        assertTrue(session.status?.budget == 3000 - curve.cost && session.start == right)
        session.undo()
        session.settle()
        assertTrue(session.start == point && session.status?.budget == 3000 && session.drawing)
        tap(Point(75.0, 305.0))
        session.settle()
        assertTrue(session.start == point && session.status?.budget == 3000 && !session.canUndo)
        session.clearStart()
        tap(Point(36.0, 100.0))
        tap(Point(140.0, 100.0))
        tap(Point(140.0, 200.0))
        session.settle()
        assertTrue(session.start == Point(130.0, 200.0) && session.canUndo)
        session.undo()
        session.settle()
        assertTrue(session.start == Point(130.0, 100.0) && session.canUndo)
        val follow = Stroke(session.start!!, 1.0).moved(Point(195.0, 160.0))
        session.touch(follow, ended = false)
        session.settle()
        assertTrue(session.preview?.allowed == true && session.preview!!.line.size > 6)
        session.stopDrawing()
        session.settle()
        assertTrue(!session.drawing && session.start == null && session.preview == null)
        // River crossing starts with no cards. An unlimited copy leaves
        // the original slot, deck, camera and roads alone.
        // Swift names this value original. Here it is originalSlot, because
        // a later case in this check already has a value named original.
        val originalSlot = session.slots[0].id
        val originalRoads = session.map!!.snapshot.roads
        // No tool is open. The catalogue shows the town's deck.
        val deck = session.deck.choices
        assertTrue(deck.all { it.remaining == 0u })
        assertTrue(deck.none { it.available })
        assertTrue(deck[0].shortName == "Small home" && deck[0].summary == "3 residents")
        assertTrue(deck[3].shortName == "Small shop" && deck[3].summary.contains("shoppers"))
        assertTrue(deck[9].summary.contains("only") && deck[9].summary.contains("workers"))
        assertTrue(deck[15].summary.contains("Iron ore → Steel"))
        assertTrue(deck[0].copy(remaining = 1u).available)
        session.copyWithUnlimitedBuildings()
        session.settle()
        assertTrue(session.slots.size == 2 && session.slots[0].id != originalSlot)
        val unlimited = session.choices
        assertTrue(unlimited.size == 16 && unlimited.all { it.remaining == null && it.available })
        assertEquals(setOf(0u, 1u, 2u, 3u), unlimited.map { it.kind }.toSet())
        assertEquals(originalRoads, session.map!!.snapshot.roads)
        fun buildingCount() = session.map!!.snapshot.buildings.size
        val count = buildingCount()
        val home = Point(150.0, 405.0)
        val destination = Point(150.0, 470.0)
        assertEquals(BuildingTool.Mode.Place(0u), session.buildingMode)
        session.touch(Stroke(Point(350.0, 345.0), 1.0), ended = false)
        session.settle()
        val office = Point(215.0, 346.0)
        val lines = session.site!!.sourceLines(tip) { Point(it.x - 172, it.y + 1) }
        assertEquals(listOf(listOf(tip, office)), lines)
        val clearOffice = Magnifier(tip, portrait, avoiding = lines)
        assertFalse(clearOffice.frame.contains(office))
        session.touch(Stroke(home, 1.0), ended = false)
        session.settle()
        assertTrue(session.site?.allowed == true && buildingCount() == count)
        assertTrue(session.site!!.sources.isEmpty())
        session.cancelTouch()
        assertNull(session.site)
        session.touch(Stroke(home, 1.0), ended = false)
        session.buildings(BuildingTool.Mode.Place(1u))
        session.settle()
        assertNull(session.site)
        session.buildings(BuildingTool.Mode.Place(0u))
        tap(home)
        tap(home)
        session.settle()
        assertTrue(buildingCount() == count + 6 && session.notice != null)
        assertTrue(session.choices.all { it.remaining == null })
        session.buildings(BuildingTool.Mode.Move)
        tap(home)
        session.touch(Stroke(destination, 1.0), ended = false)
        session.settle()
        assertEquals(true, session.site?.allowed)
        session.touch(Stroke(home, 1.0), ended = false)
        session.cancelTouch()
        session.settle()
        assertTrue(session.site == null && session.selection != null)
        session.touch(Stroke(destination, 1.0), ended = false)
        session.settle()
        assertEquals(true, session.site?.allowed)
        tap(destination)
        assertNull(session.site)
        session.settle()
        assertTrue(session.selection == null && session.saved)
        session.export(session.slots[0].id)
        session.settle()
        output(".buildings.json").writeBytes(session.document!!)
        session.buildings(BuildingTool.Mode.Remove)
        tap(destination)
        session.settle()
        assertTrue(session.selection?.plot?.y == 470f && buildingCount() == count + 6)
        // The Swift check calls clearStart, which Back calls on iOS.
        session.back()
        session.removeSelected()
        session.settle()
        assertEquals(count + 6, buildingCount())
        tap(destination)
        session.settle()
        session.removeSelected()
        session.settle()
        assertEquals(count, buildingCount())
        session.undo()
        session.settle()
        assertEquals(count + 6, buildingCount())
        session.redo()
        session.settle()
        assertEquals(count, buildingCount())
        assertEquals(16, session.choices.size)
        session.undo()
        session.settle()
        assertEquals(count + 6, buildingCount())
        // Interleave roads and buildings. The first Undo restores the
        // road pin. The next one must not leave a pin on a removed plot.
        session.street()
        tap(Point(130.0, 100.0))
        tap(Point(140.0, 200.0))
        session.settle()
        assertNotEquals(originalRoads, session.map!!.snapshot.roads)
        session.undo()
        session.settle()
        assertEquals(Point(130.0, 100.0), session.start)
        session.undo()
        session.settle()
        assertTrue(session.start == null && buildingCount() == count + 6)
        session.load(Source.Open(originalSlot))
        session.settle()
        // The load closed the tool. The deck is the original's again.
        assertTrue(session.deck.choices.all { it.remaining == 0u })
        assertEquals(count, buildingCount())

        val broken = Json.parseToJsonElement(river.decodeToString()).jsonObject
        fun file(town: Map<String, JsonElement>) = JsonObject(town).toString().encodeToByteArray()
        for ((key, value) in listOf(
            "people" to JsonPrimitive(-1), "people" to JsonPrimitive(99), "map" to JsonPrimitive(-1),
            "camera" to JsonObject(emptyMap()), "name" to JsonPrimitive("🚘".repeat(25)),
            "game" to JsonPrimitive("AQID"), "game" to JsonPrimitive("/////w=="),
        )) {
            val reason = assertFailsWith<TownError> { store.add(file(broken + (key to value))) }.reason
            // The last one is a save from a later Roadwright.
            assertEquals(if (value == JsonPrimitive("/////w==")) Reason.NEWER else Reason.DAMAGED, reason)
        }
        // The web game writes numbers as numbers and always writes a camera.
        for (bad in listOf(file(broken + ("people" to JsonPrimitive("4"))), file(broken - "camera"), "damaged".encodeToByteArray())) {
            assertEquals(Reason.DAMAGED, assertFailsWith<TownError> { store.add(bad) }.reason)
        }
        assertEquals(1, store.slots().size)

        val reopened = TownStore(root).resume()!!
        assertContentEquals(town.game.save(), reopened.game.save())
        output().writeBytes(reopened.export())
        val seed = JsonPrimitive(UInt.MAX_VALUE.toLong())
        val other = store.add(file(broken + ("camera" to JsonNull) + ("map" to seed)))
        val written = Json.parseToJsonElement(other.export().decodeToString()).jsonObject
        assertTrue(written["camera"] is JsonNull && written["map"] == seed)
        assertNotEquals(town.id, other.id)
        assertEquals(other.id, store.slots()[0].id)
        val first = store.open(town.id)
        assertContentEquals(town.game.save(), first.game.save())
        assertEquals(listOf(town.id, other.id), store.slots().map { it.id })

        // Not in the Swift check: a camera that no file can hold is left out.
        // The town itself is still saved.
        val nowhere = listOf(
            Camera(Double.NaN, 400.0, 1.05), Camera(250.0, Double.POSITIVE_INFINITY, 1.05),
            Camera(250.0, 400.0, Double.NaN), Camera(250.0, 400.0, Double.NEGATIVE_INFINITY),
            Camera(250.0, 400.0, 0.0), Camera(250.0, 400.0, -1.0),
        )
        for (lost in nowhere) {
            store.save(first.copy(camera = lost))
            val kept = store.resume()!!
            assertNull(kept.camera)
            assertContentEquals(town.game.save(), kept.game.save())
        }
        val placed = Camera(-12.5, 400.0, 0.3)
        store.save(first.copy(camera = placed))
        assertEquals(placed, store.resume()?.camera)

        // From SandboxCheck: the named copy that the web game opens. The
        // rest of that check comes with free build and the sandbox.
        val copies = store("Sandbox")
        val original = copies.add(river)
        original.game.setFreeBuild(true)
        copies.save(original)
        val free = session(copies)
        free.load(Source.Resume)
        free.settle()
        val slot = free.slots[0]
        assertTrue(free.status?.freeBuild == true && free.status?.level == 1u)
        val bytes = copies.raw(original.id)
        free.saveCopy("  River copy  ")
        free.settle()
        val copy = free.slots[1]
        assertEquals("River copy 2", free.slots.suggestedName("River", copy = true))
        val long = free.slots.suggestedName("🚘".repeat(24), copy = true)
        assertTrue(long.length <= Town.NAME_LIMIT && long.endsWith(" copy"))
        assertTrue(copy.id != original.id && copy.title == "River copy" && copy.backup == null)
        assertEquals(slot, free.slots.first())
        assertContentEquals(bytes, copies.raw(original.id))
        output(".copy.json").writeBytes(copies.raw(copy.id))
        for (bad in listOf(" ", " river COPY ", "🚘".repeat(25))) {
            free.saveCopy(bad)
            free.waitForInput()
            assertNotNull(free.error)
            assertEquals(listOf(slot, copy), free.slots)
            free.error = null
        }

        // Not in the Swift check: a copy can go. The town on screen cannot.
        free.deleteLocal(slot)
        free.waitForInput()
        assertNotNull(free.error)
        assertEquals(listOf(slot, copy), free.slots)
        free.error = null
        free.deleteLocal(copy)
        free.settle()
        assertEquals(listOf(slot), free.slots)
        assertNull(copies.directory.listFiles()!!.find { it.name.startsWith(copy.file.text) })
    }

    // The road cases at the end of the Swift check: kinds of road, a road
    // the town has not reached and a divided highway.
    @Test
    fun roads() = checking {
        val store = store("Roads")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        val original = session.slots[0].id
        val originalRoads = session.map!!.snapshot.roads
        fun tap(p: Point) = session.touch(Stroke(p, 1.05), ended = true)
        val roads = StreetTool.roads
        assertTrue(roads.size == 12 && session.status?.level == 1u)
        session.street(roads[1])
        assertFalse(session.drawing)
        val oldBudget = session.status?.budget
        allTools(session, store)
        assertTrue(session.slots.first().id != original && session.status?.level == 5u)
        assertEquals(oldBudget, session.status?.budget)
        session.street(roads[0])
        tap(Point(130.0, 170.0))
        session.street(roads[1])
        tap(Point(130.0, 75.0))
        session.settle()
        assertTrue(session.map!!.roads.any { it.width == roads[1].width })
        session.undo()
        session.settle()
        assertEquals(Point(130.0, 170.0), session.start)
        session.street(roads[11], paired = true)
        session.settle()
        assertTrue(session.start == null && session.paired)
        tap(Point(150.0, 680.0))
        tap(Point(350.0, 680.0))
        session.settle()
        assertTrue(session.canUndo && session.map!!.directions.size == 2)
        session.street(roads[0])
        session.undo()
        session.settle()
        assertTrue(session.start == null && session.map!!.snapshot.roads == originalRoads)
        session.load(Source.Open(original))
        session.settle()
        // The Swift check reads that the session's road went back to the
        // plain street. Here loading a town closes the street tool, which
        // holds the road.
        assertTrue(session.tool == null && session.status?.level == 1u)
        assertEquals(originalRoads, session.map!!.snapshot.roads)
    }
}
