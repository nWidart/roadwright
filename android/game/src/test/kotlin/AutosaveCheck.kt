package com.playroadwright.game

import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds

// The autosave while the town plays writes its file on another thread, so
// the next step need not wait for the disk. These check that it still
// lands in order, and that `saved` still means the town is on the disk.
class AutosaveCheck {
    // A town one step before an autosave, open in a session.
    private class Opened(val session: Session, val store: TownStore, val reference: Town)

    private suspend fun Checking.open(name: String, owner: UUID? = null): Opened {
        val store = store(name)
        // Another town, behind the one that plays.
        store.add(river)
        val reference = store.add(river, owner)
        reference.game.advance(99u)
        store.save(reference)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        assertEquals(99uL, session.status?.tick)
        return Opened(session, store, reference)
    }

    // Play into the autosave at tick 100 and stop. `then` runs at once
    // after the step that queued it, while its file may still be on its
    // way to the disk.
    private suspend fun Opened.autosave(then: suspend () -> Unit) {
        session.play(Playback.Speed.FASTEST)
        var wakes = 0
        session.play { deadline ->
            wakes += 1
            if (wakes == 1) return@play deadline + 1.seconds
            assertEquals(100uL, session.status?.tick)
            session.playing = false
            then()
            deadline
        }
        assertEquals(2, wakes)
    }

    private fun TownStore.tick(id: UUID) = Town.open(id, raw(id)).game.advance(0u).tick

    @Test
    fun `an autosave writes the same bytes as a save`() = checking {
        val opened = open("Same")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        opened.autosave {
            // `saved` never runs ahead of the file.
            if (session.saved) assertEquals(100uL, store.tick(reference.id))
            session.waitForInput()
        }
        assertTrue(session.saved)
        assertNull(session.error)
        reference.game.advance(1u)
        val expected = reference.copy(camera = session.camera).export()
        assertContentEquals(expected, store.raw(reference.id))
    }

    @Test
    fun `a save right after an autosave leaves the newer town`() = checking {
        val opened = open("Newer")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        opened.autosave {
            session.step(5)
            session.save()
        }
        session.settle()
        assertTrue(session.saved)
        assertEquals(105uL, store.tick(reference.id))
    }

    @Test
    fun `a rename right after an autosave keeps both`() = checking {
        val opened = open("Rename")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        opened.autosave { session.rename("Renamed") }
        session.settle()
        assertTrue(session.saved)
        val town = Town.open(reference.id, store.raw(reference.id))
        assertEquals("Renamed", town.name)
        assertEquals(100uL, town.game.advance(0u).tick)
    }

    @Test
    fun `a town switch right after an autosave keeps the town it left`() = checking {
        val opened = open("Switch")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        opened.autosave {
            session.step(3)
            session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Other"))
        }
        session.settle()
        assertEquals(103uL, store.tick(reference.id))
        assertEquals("Other", session.slots[0].title)
        assertEquals(0uL, session.status?.tick)
        assertTrue(session.saved)
    }

    @Test
    fun `a flush waits for an autosave`() = checking {
        val opened = open("Flush")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        var flushed = false
        opened.autosave { flushed = session.flush() }
        assertTrue(flushed && session.saved)
        assertEquals(100uL, store.tick(reference.id))
    }

    @Test
    fun `a backed-up town gets its revision once the autosave is written`() = checking {
        val owner = UUID.randomUUID()
        val opened = open("Backup", owner)
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val before = session.slots[0]
        val other = session.slots[1]
        var upload: TownUpload? = null
        opened.autosave {
            // Both wait for the autosave to write its file and the index.
            upload = session.upload(before, owner, "Test")
            session.deleteLocal(other)
        }
        session.settle()
        // The revision the upload asked for was gone by the time it read.
        assertNull(upload)
        val after = session.slots.single()
        assertNotEquals(before.file, after.file)
        assertTrue(session.saved && after.pending(owner))
        assertEquals(store.slots(), session.slots)
        assertEquals(100uL, store.tick(reference.id))
        val sent = assertNotNull(session.upload(after, owner, "Test"))
        assertContentEquals(store.raw(reference.id), sent.body)
    }

    @Test
    fun `a failed autosave stays unsaved and shows the error`() = checking {
        val opened = open("Failed")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val index = store.directory.resolve("towns.json")
        val data = index.readBytes()
        index.writeText("broken")
        opened.autosave { session.waitForInput() }
        assertTrue(!session.saved && session.error != null)
        index.writeBytes(data)
        session.error = null
        session.save()
        session.settle()
        assertTrue(session.saved)
        assertEquals(100uL, store.tick(reference.id))
    }
}
