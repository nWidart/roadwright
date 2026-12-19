package com.playroadwright.game

import com.playroadwright.game.TownError.Reason
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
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

// Ports ios/Check.swift, without the cases that need a tool, the stroke or
// the magnifier.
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
        assertTrue(town.game.buildBridge())
        store.save(town)

        val build = store("Build")
        val session = session(build)
        session.load(Source.Import(river))
        session.settle()
        assertEquals(3000, session.status?.budget)
        assertTrue(session.saved && !session.canUndo && session.map != null)
        session.buildBridge()
        session.settle()
        assertTrue(session.status?.budget == 2760 && session.saved && session.canUndo)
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
}
