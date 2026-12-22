package com.playroadwright.game

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.campaign
import com.playroadwright.game.towns.read
import com.playroadwright.game.towns.suggestedName
import com.playroadwright.game.towns.text
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.Game

// Ports ios/SandboxCheck.swift: `checkSandbox` and, with the cloud,
// `checkCopySync`. The named copy that the web game opens is written by
// Check.kt, which ported the start of this check first.
class SandboxCheck {
    @Test
    fun checkSandbox() = checking {
        val store = TownStore(root)
        val original = store.add(river)
        val session = session(store)
        // Free build is switched in Settings, which show it only then.
        val progress = Progress(session, Inspection(session))
        assertFalse(progress.hasFreeBuild, "Settings offer Free build without a town")
        session.load(Source.Resume)
        session.waitForInput()
        assertTrue(progress.hasFreeBuild)
        val slot = session.slots[0]
        progress.setFreeBuild(true)
        session.waitForInput()
        val free = store.resume()!!
        assertTrue(free.game.progression().freeBuild && free.game.progression().mission != null)
        assertTrue(session.status?.freeBuild == true && session.status?.level == 1u)
        assertEquals(1u, progress.visibleLevel)
        val bytes = store.raw(original.id)
        session.saveCopy("  River copy  ")
        session.waitForInput()
        val copy = session.slots[1]
        assertEquals("River copy 2", session.slots.suggestedName("River", copy = true))
        val long = session.slots.suggestedName("🚘".repeat(24), copy = true)
        assertTrue(long.length <= Town.NAME_LIMIT && long.endsWith(" copy"))
        assertTrue(copy.id != original.id && copy.title == "River copy" && copy.backup == null)
        assertTrue(session.slots.first() == slot && store.raw(original.id).contentEquals(bytes))
        for (bad in listOf(" ", " river COPY ", "🚘".repeat(25))) {
            session.saveCopy(bad)
            session.waitForInput()
            assertTrue(session.error != null && session.slots == listOf(slot, copy))
            session.error = null
        }
        progress.setFreeBuild(false)
        session.waitForInput()
        assertEquals(false, store.resume()?.game?.progression()?.freeBuild)
        session.street()
        for (x in listOf(137.0, 370.0)) {
            session.touch(Stroke(Point(x, 400.0), 1.05), ended = true)
        }
        session.waitForInput()
        assertTrue(session.canUndo && session.status?.budget == 2760)
        val notes = session.notes
        assertEquals(1, notes.size)
        session.stopDrawing()
        val view = Camera(150.0, 300.0, 2.0)
        session.camera = view
        session.saveCamera()
        assertNotNull(session.cameraSave)

        // If saving the original fails, keep playing it. Retry after recovering the index.
        val index = root.resolve("towns.json")
        val contents = index.readBytes()
        index.writeText("[]")
        session.load(Source.Sandbox)
        session.waitForInput()
        assertTrue(!session.sandbox && session.canUndo && session.error != null)
        session.error = null
        index.writeBytes(contents)
        session.load(Source.Sandbox)
        session.waitForInput()
        var before = store.raw(original.id)
        assertTrue(session.sandbox && session.status?.freeBuild == true && session.camera == null)
        assertFalse(progress.hasFreeBuild, "Settings offer Free build in the sandbox")
        assertNull(session.cameraSave)
        session.camera = view
        session.saveCamera()
        assertNull(session.cameraSave)
        assertTrue(session.map?.roads?.size == 2 && !session.canUndo)
        // iOS reads the mission from the town overview and the deck from
        // the building catalogue. Ask the town for both.
        assertNull(session.read { it.progression() }?.mission)
        assertEquals(false, session.campaign())
        assertTrue(session.map?.snapshot?.unlockable?.isEmpty() == true)
        assertEquals(view, store.resume()?.camera)

        progress.setFreeBuild(false)
        session.saveCopy("Leak")
        session.rename("Leak")
        // Not in the Swift check: a town to open, such as a file sent from
        // another app, waits until the player leaves, and they hear why.
        session.load(Source.AllTools("All tools", freeBuild = false))
        assertEquals(Session.EXIT_SANDBOX_FIRST, session.error)
        session.error = null
        session.load(Source.Open(copy.id))
        assertEquals(Session.EXIT_SANDBOX_FIRST, session.error)
        session.error = null
        session.load(Source.Import(river))
        assertEquals(Session.EXIT_SANDBOX_FIRST, session.error)
        session.error = null
        session.save()
        session.waitForInput()
        assertTrue(session.sandbox && session.slots == listOf(slot, copy) && session.status?.freeBuild == true)
        session.load(Source.ExitSandbox)
        session.waitForInput()
        assertTrue(!session.sandbox && progress.hasFreeBuild && session.camera == view && session.canUndo)
        assertTrue(session.status?.budget == 2760 && session.status?.freeBuild == false)
        assertContentEquals(before, store.raw(original.id))
        assertEquals(listOf(slot, copy), store.slots())
        // Not in the Swift check: the street keeps its note, so Undo puts
        // the street tool's pin back where the street began. Undo and Redo
        // save the town again.
        assertEquals(notes, session.notes)
        session.street()
        session.undo()
        session.waitForInput()
        assertNotNull((session.tool as StreetTool).start)
        session.redo()
        session.waitForInput()
        session.stopDrawing()
        assertTrue(session.status?.budget == 2760 && session.error == null)
        before = store.raw(original.id)
        session.deleteLocal(slot)
        session.waitForInput()
        assertTrue(store.resume()?.id == original.id && session.slots.size == 2)
        session.error = null
        // A bad file path must leave the slot recoverable and the original intact.
        val path = root.resolve("${copy.file.text}.json")
        val copyData = path.readBytes()
        path.delete()
        assertTrue(path.mkdir())
        session.deleteLocal(copy)
        session.waitForInput()
        assertTrue(session.error != null && store.slots() == listOf(slot, copy))
        session.error = null
        path.delete()
        path.writeBytes(copyData)
        session.load(Source.Open(copy.id))
        session.waitForInput()
        assertTrue(session.status?.freeBuild == true && session.status?.budget == 3000)
        assertFailsWith<TownError> { store.deleteLocal(copy) }
        session.rename("Renamed")
        session.waitForInput()
        val renamed = session.slots[0]
        session.load(Source.New(StartMap.Seed(42u), ""))
        session.waitForInput()
        assertEquals(false, session.status?.freeBuild)
        assertFailsWith<TownError> { store.deleteLocal(copy) }
        session.deleteLocal(renamed)
        session.waitForInput()
        assertFalse(root.resolve("${renamed.file.text}.json").exists())
        assertContentEquals(before, store.raw(original.id))
        val campaign = session.slots[0]
        val campaignData = store.raw(campaign.id)
        session.load(Source.AllTools("  Practice  ", freeBuild = true))
        session.waitForInput()
        val practice = session.slots[0]
        assertTrue(practice.id != campaign.id && practice.title == "Practice")
        assertTrue(session.status?.freeBuild == true && session.status?.level == 5u)
        assertTrue(!session.sandbox && session.saved)
        val reopened = store.resume()!!
        assertTrue(reopened.id == practice.id && reopened.game.progression().freeBuild)
        assertNull(reopened.game.progression().mission)
        session.load(Source.Open(campaign.id))
        session.waitForInput()
        session.load(Source.AllTools("practice", freeBuild = true))
        session.waitForInput()
        assertTrue(session.error != null && session.slots.first() == campaign)
        session.error = null
        assertTrue(session.status?.freeBuild == false && session.status?.level == 1u)
        assertContentEquals(campaignData, store.raw(campaign.id))
        session.load(Source.Open(practice.id))
        session.waitForInput()
        assertTrue(session.status?.freeBuild == true && session.status?.level == 5u)
        session.load(Source.Open(campaign.id))
        session.waitForInput()
        session.load(Source.Sandbox)
        session.waitForInput()
        assertNull(progress.visibleLevel)
        assertEquals(Game(42u).map().terrain, session.map?.snapshot?.terrain)
        assertTrue(session.error == null && session.sandbox)
    }

    // A comparison closed before a visit to the sandbox stays closed after
    // it, until the next road edit.
    @Test
    fun `a closed commute comparison stays closed after the sandbox`() = checking {
        val session = session(store("towns"))
        val progress = Progress(session, Inspection(session))
        session.load(Source.Import(river))
        session.settle()
        val edits = session.read { it.roadEdits() }!!
        val sample = CommuteSample(count = 3u, before = 30f, after = 20f, faster = 2u)
        progress.commutes = CommuteFeedback.Showing(sample, edits).close()
        val closed = progress.commutes
        session.load(Source.Sandbox)
        session.settle()
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
        session.load(Source.ExitSandbox)
        session.settle()
        assertEquals(closed, progress.commutes)
        assertEquals(edits, session.read { it.roadEdits() })
        session.street()
        for (x in listOf(137.0, 370.0)) session.touch(Stroke(Point(x, 400.0), 1.05), ended = true)
        session.settle()
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
        // Another town starts afresh.
        progress.commutes = closed
        session.load(Source.Import(river))
        session.settle()
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
    }

    // Not in the Swift check: the sandbox saves nothing while it plays,
    // exports nothing, and a relaunch opens the town it left.
    @Test
    fun `the sandbox lives only in memory`() = checking {
        val store = TownStore(root)
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        val slot = session.slots.single()
        assertEquals(true, session.campaign())
        session.load(Source.Sandbox)
        session.settle()
        // Entering saved the town once, as Kotlin writes it.
        val bytes = store.raw(slot.id)
        assertTrue(session.sandbox && !session.saved)
        session.step(Playback.SAVE_INTERVAL.toInt())
        session.save()
        session.settle()
        assertTrue(session.status!!.tick >= Playback.SAVE_INTERVAL)
        session.export(slot.id)
        session.settle()
        assertNull(session.document)
        session.flush()
        assertContentEquals(bytes, store.raw(slot.id))
        assertEquals(listOf(slot), store.slots())
        val relaunch = session(store)
        relaunch.load(Source.Resume)
        relaunch.settle()
        assertTrue(!relaunch.sandbox && relaunch.status?.tick == 0uL && relaunch.slots == listOf(slot))
        // A second sandbox waits until the player leaves the first.
        session.load(Source.Sandbox)
        assertEquals(Session.EXIT_SANDBOX_FIRST, session.error)
        session.error = null
        session.settle()
        assertTrue(session.sandbox && session.status!!.tick >= Playback.SAVE_INTERVAL)
        session.load(Source.ExitSandbox)
        session.settle()
        assertTrue(!session.sandbox && session.status?.tick == 0uL)
        session.load(Source.ExitSandbox)
        session.settle()
        assertTrue(!session.sandbox && session.slots == listOf(slot))
    }

    @Test
    fun checkCopySync() = checking {
        val store = TownStore(root)
        val server = CloudServer()
        val cloud = cloud(forgetful) { server }
        val session = session(store, cloud)
        suspend fun settle() = session.settle(cloud)
        cloud.signIn(session) { "example" }
        settle()
        session.load(Source.New(StartMap.Classic(ClassicMap.RIVER), "West"))
        settle()
        val original = session.slots[0]
        val bytes = store.raw(original.id)
        server.offline = true
        // A copy includes the live view even when autosave has not recorded it.
        session.camera = Camera(25.0, 120.0, 3.0)
        session.saveCopy("East")
        settle()
        val pending = session.slots[1]
        assertTrue(pending.pending(server.owner) && cloud.notice != null)
        assertTrue(pending.backup?.id != original.backup?.id && pending.backup?.revision != original.backup?.revision)
        val east = Town.open(pending.id, store.raw(pending.id))
        assertEquals(session.camera, east.camera)
        assertContentEquals(bytes, store.raw(original.id))
        session.camera = null

        // Removing a pending copy also drops its upload. A late receipt cannot bring it back.
        session.saveCopy("Temporary")
        settle()
        val temporary = session.slots[1]
        assertNotNull(store.upload(temporary, server.owner, "Android check"))
        session.deleteLocal(temporary)
        session.confirm(temporary)
        settle()
        assertNull(store.upload(temporary, server.owner, "Android check"))
        assertEquals(listOf(original, pending), session.slots)
        server.offline = false
        cloud.sync(session)
        settle()
        assertTrue(!session.slots[1].pending(server.owner) && cloud.history.size == 2)
        val history = cloud.history.map { it.path }
        session.load(Source.Sandbox)
        settle()
        session.playing = true
        session.play { deadline ->
            if (session.status!!.tick >= 100uL) session.playing = false
            deadline + 1.seconds
        }
        session.save()
        settle()
        assertTrue(session.status!!.tick == 100uL && session.sandbox)
        assertTrue(store.raw(original.id).contentEquals(bytes) && session.slots[0] == original)
        session.load(Source.ExitSandbox)
        settle()
        assertEquals(0uL, session.status!!.tick)
        session.deleteLocal(session.slots[1])
        cloud.sync(session)
        settle()
        assertTrue(session.slots == listOf(original) && cloud.history.map { it.path } == history)
        assertFalse(root.resolve("${pending.file.text}.json").exists())
        cloud.restore(cloud.history[0], session) {}
        settle()
        assertTrue(session.slots[0].title == "East" && session.slots[0].backup == null)
        assertTrue(session.slots[0].id != pending.id && session.slots[1] == original)
        assertEquals(east.camera, session.camera)
    }
}
