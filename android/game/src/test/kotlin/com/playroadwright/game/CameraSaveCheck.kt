package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.text
import java.util.UUID
import kotlin.coroutines.cancellation.CancellationException
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.yield
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject

// Ports ios/CameraSaveCheck.swift. What it says about uploads comes with
// the cloud.
class CameraSaveCheck {
    @Test
    fun checkCameraSaves() = checking {
        val store = TownStore(root)
        val owner = UUID.randomUUID()
        val session = session(store)
        val town = store.add(river, owner)
        session.load(Source.Resume)
        session.settle()
        val original = session.slots[0]
        val first = Camera(70.0, 80.0, 2.0)
        val second = Camera(120.0, 100.0, 3.0)
        fun move(view: Camera) {
            session.camera = view
            session.saveCamera()
        }

        // A burst leaves the input queue free. The first deadline still saves the last view.
        move(first)
        val pending = session.cameraSave
        session.cancelTouch()
        session.settle()
        assertTrue(!session.saved && session.slots[0] == original)
        move(second)
        assertTrue(pending != null && session.cameraSave === pending)
        pending.join()
        session.settle()
        // A backed-up town keeps every save as a revision of its own.
        assertTrue(session.saved && session.slots[0].pending(owner))
        assertNotEquals(original.file, session.slots[0].file)
        assertEquals(session.slots[0].revision, session.slots[0].backup?.revision)
        assertEquals(listOf("${session.slots[0].file.text}.json", "towns.json"), root.list()!!.sorted())
        val link = Json.parseToJsonElement(root.resolve("towns.json").readText()).jsonArray[0].jsonObject["backup"]
        assertEquals(setOf("owner", "id", "revision", "uploaded"), link?.jsonObject?.keys)
        assertEquals(second, store.resume()?.camera)
        session.saveCamera()
        assertNull(session.cameraSave)

        // Explicit and background saves still flush immediately.
        val unchanged = session.slots[0]
        session.save()
        session.settle()
        assertEquals(unchanged, session.slots[0])
        move(first)
        session.save()
        session.settle()
        assertTrue(session.saved && session.cameraSave == null)
        assertEquals(first, store.resume()?.camera)

        // A queued build includes the camera. Undo and export must each write their own state.
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        move(second)
        session.settle()
        val built = store.resume()!!
        assertTrue(session.canUndo && session.saved && session.cameraSave == null)
        assertTrue(built.camera == second && built.game.advance(0u).budget == 2760)
        move(first)
        session.undo()
        session.settle()
        val undone = store.resume()!!
        assertTrue(session.canRedo && undone.camera == first && undone.game.advance(0u).budget == 3000)
        move(second)
        session.export(town.id)
        session.settle()
        val exported = Town.open(town.id, session.document!!)
        assertEquals(second, exported.camera)
        assertContentEquals(undone.game.save(), exported.game.save())

        // An older save must not clear a release that arrives after it took its snapshot.
        session.stopDrawing()
        session.settle()
        move(first)
        session.save()
        // The save drops the waiting camera save as it takes its snapshot.
        while (session.cameraSave != null) yield()
        move(second)
        session.settle()
        assertTrue(!session.saved && session.cameraSave != null)
        assertEquals(first, store.resume()?.camera)
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Other"))
        session.settle()
        val old = Town.open(town.id, store.raw(town.id))
        assertTrue(old.camera == second && session.slots[1].pending(owner))
        assertTrue(session.saved && session.camera == null && session.cameraSave == null)

        // The regular checkpoint absorbs the pending view.
        session.play(Playback.Speed.FASTEST)
        session.play { deadline ->
            if (session.status?.tick == 99uL) move(second)
            if (session.status?.tick == 100uL) throw CancellationException()
            deadline
        }
        session.playing = false
        session.settle()
        val checkpoint = store.resume()!!
        assertTrue(checkpoint.camera == second && checkpoint.game.advance(0u).tick == 100uL)
        assertTrue(session.saved && session.cameraSave == null)

        // Losing the index must leave the camera dirty and allow an explicit retry.
        val index = root.resolve("towns.json")
        val data = index.readBytes()
        index.writeText("broken")
        move(first)
        assertNotNull(session.cameraSave).join()
        session.waitForInput()
        assertTrue(!session.saved && session.error != null && session.cameraSave == null)
        index.writeBytes(data)
        session.error = null
        session.save()
        session.settle()
        assertTrue(session.saved)
        assertEquals(first, store.resume()?.camera)
    }
}
