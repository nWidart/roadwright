package com.playroadwright.game

import java.io.IOException
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.async
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull

// The autosave while the town plays writes its file on another thread, so
// the next step need not wait for the disk. These hold that write open,
// to check that the town goes on meanwhile, that every later file call
// waits for it, and that `saved` still means the town is on the disk.
class AutosaveCheck {
    // A town one step before an autosave, open in a session.
    private class Opened(val session: Session, val store: TownStore, val reference: Town)

    // Holds every autosave write of `store` until `open`, then lets it
    // write, or fail with `failure`.
    private class Hold(store: TownStore, private val failure: Exception? = null) {
        private val started = CountDownLatch(1)
        private val gate = CountDownLatch(1)

        init {
            store.beforeAutosave = {
                started.countDown()
                gate.await()
                failure?.let { throw it }
            }
        }

        // An autosave has begun to write and waits here.
        fun waiting() = started.await(5, TimeUnit.SECONDS)

        fun open() = gate.countDown()
    }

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
    // after the step that queued it, while `hold` keeps its file from
    // the disk.
    private suspend fun Opened.autosave(hold: Hold, then: suspend () -> Unit) {
        session.play(Playback.Speed.FASTEST)
        var wakes = 0
        session.play { deadline ->
            wakes += 1
            if (wakes == 1) return@play deadline + 1.seconds
            assertEquals(100uL, session.status?.tick)
            session.playing = false
            assertTrue(hold.waiting())
            then()
            deadline
        }
        assertEquals(2, wakes)
    }

    // Give what was just queued the time to finish, which it may only do
    // if it does not wait for the held write. Then let the write go.
    private suspend fun Opened.release(hold: Hold) {
        withTimeoutOrNull(300.milliseconds) { session.waitForQueue() }
        hold.open()
    }

    private fun TownStore.tick(id: UUID) = Town.open(id, raw(id)).game.advance(0u).tick

    @Test
    fun `the town steps while an autosave writes`() = checking {
        val opened = open("Steps")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val hold = Hold(store)
        opened.autosave(hold) {
            session.step(3)
            withTimeout(5.seconds) { session.waitForQueue() }
            assertEquals(103uL, session.status?.tick)
            // The file and `saved` are as they were until the write ends.
            assertEquals(99uL, store.tick(reference.id))
            assertFalse(session.saved)
            hold.open()
        }
        session.settle()
        assertEquals(100uL, store.tick(reference.id))
        // The town went on after the autosave read it.
        assertFalse(session.saved)
    }

    @Test
    fun `an autosave writes the same bytes as a save`() = checking {
        val opened = open("Same")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val hold = Hold(store)
        opened.autosave(hold) {
            assertFalse(session.saved)
            hold.open()
        }
        session.settle()
        assertTrue(session.saved)
        reference.game.advance(1u)
        val expected = reference.copy(camera = session.camera).export()
        assertContentEquals(expected, store.raw(reference.id))
    }

    @Test
    fun `a save right after an autosave leaves the newer town`() = checking {
        val opened = open("Newer")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val hold = Hold(store)
        opened.autosave(hold) {
            session.step(5)
            session.save()
            opened.release(hold)
        }
        session.settle()
        assertTrue(session.saved)
        assertEquals(105uL, store.tick(reference.id))
    }

    @Test
    fun `a rename right after an autosave keeps both`() = checking {
        val opened = open("Rename")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val hold = Hold(store)
        opened.autosave(hold) {
            session.rename("Renamed")
            opened.release(hold)
        }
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
        val hold = Hold(store)
        opened.autosave(hold) {
            session.step(3)
            session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Other"))
            opened.release(hold)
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
        val hold = Hold(store)
        var flushed = false
        opened.autosave(hold) {
            val flushing = async { session.flush() }
            opened.release(hold)
            flushed = flushing.await()
        }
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
        val hold = Hold(store)
        var upload: TownUpload? = null
        opened.autosave(hold) {
            // Both wait for the autosave to write its file and the index.
            val uploading = async { session.upload(before, owner, "Test") }
            session.deleteLocal(other)
            opened.release(hold)
            upload = uploading.await()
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
        val hold = Hold(store, IOException("The disk is full."))
        opened.autosave(hold) {
            hold.open()
            session.waitForInput()
        }
        assertTrue(!session.saved && session.error == "The disk is full.")
        assertEquals(99uL, store.tick(reference.id))
        session.error = null
        session.save()
        session.settle()
        assertTrue(session.saved)
        assertEquals(100uL, store.tick(reference.id))
    }

    @Test
    fun `a failed autosave that a newer save replaced shows no error`() = checking {
        val opened = open("Replaced")
        val (session, store, reference) = Triple(opened.session, opened.store, opened.reference)
        val hold = Hold(store, IOException("The disk is full."))
        var flushed = false
        opened.autosave(hold) {
            // The player leaves the app while the autosave writes.
            val flushing = async { session.flush() }
            opened.release(hold)
            flushed = flushing.await()
        }
        assertTrue(flushed && session.saved)
        assertNull(session.error)
        assertEquals(100uL, store.tick(reference.id))
    }
}
