package com.playroadwright.game

import com.playroadwright.game.cloud.TownUpload
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import java.io.IOException
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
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
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull

// The autosave while the town plays writes its file on another thread, so
// the next step need not wait for the disk. These hold that write open,
// to check that the town goes on meanwhile, that every later file call
// waits for it, and that `saved` still means the town is on the disk.
class AutosaveCheck {
    // A town one step before an autosave, open in a session.
    private data class Opened(val session: Session, val store: TownStore, val reference: Town)

    // Holds every autosave write of `session` until `open`, then lets it
    // write, or fail with `failure`. A write held for 5 s fails instead,
    // and `timedOut` says so, so a check that never opens it ends.
    private class Hold(session: Session, private val failure: Exception? = null) {
        private val started = CountDownLatch(1)
        private val gate = CountDownLatch(1)
        @Volatile
        var timedOut = false
            private set

        init {
            session.autosaveWrite = { write ->
                started.countDown()
                if (!gate.await(5, TimeUnit.SECONDS)) {
                    timedOut = true
                    throw IllegalStateException("An autosave was held for 5 s")
                }
                failure?.let { throw it }
                write()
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
        return Opened(openBeforeAutosave(store, reference), store, reference)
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
            try {
                assertEquals(100uL, session.status?.tick)
                session.playing = false
                assertTrue(hold.waiting())
                then()
            } finally {
                hold.open()
            }
            deadline
        }
        assertEquals(2, wakes)
        assertFalse(hold.timedOut, "The step waited for the autosave write")
    }

    // Let the write go once what was just queued, and `waiting`, have
    // had 300 ms to finish. Each must wait for the held write, so neither
    // may have finished. With the files lock in place this holds on any
    // machine. Without it, a call finishes in a few milliseconds, so this
    // fails, but a very slow machine could take longer than 300 ms. Most
    // checks also look at the files in the end, where a call that did not
    // wait lands before the older autosave and shows. Export, confirm,
    // import and the sandbox write the same town the autosave does, so
    // for them this wait is the only proof.
    private suspend fun Opened.release(hold: Hold, waiting: Deferred<*>? = null) {
        val queued = withTimeoutOrNull(300.milliseconds) { session.waitForQueue() } != null
        assertFalse(queued || waiting?.isCompleted == true, "It did not wait for the autosave write")
        hold.open()
    }

    private fun TownStore.tick(id: UUID) = Town.open(id, raw(id)).game.advance(0u).tick

    @Test
    fun `the town steps while an autosave writes`() = checking {
        val opened = open("Steps")
        val (session, store, reference) = opened
        val hold = Hold(session)
        val saves = session.saves
        opened.autosave(hold) {
            session.step(3)
            withTimeout(5.seconds) { session.waitForQueue() }
            assertEquals(103uL, session.status?.tick)
            // The file and `saved` are as they were until the write ends.
            assertEquals(99uL, store.tick(reference.id))
            assertTrue(!session.saved && session.saves == saves)
            hold.open()
        }
        session.settle()
        assertEquals(100uL, store.tick(reference.id))
        // The town went on after the autosave read it.
        assertTrue(!session.saved && session.saves == saves + 1)
    }

    @Test
    fun `an autosave writes the same bytes as a save`() = checking {
        val opened = open("Same")
        val (session, store, reference) = opened
        val hold = Hold(session)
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
        val (session, store, reference) = opened
        val hold = Hold(session)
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
        val (session, store, reference) = opened
        val hold = Hold(session)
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
        val (session, store, reference) = opened
        val hold = Hold(session)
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
        val (session, store, reference) = opened
        val hold = Hold(session)
        var flushed = false
        opened.autosave(hold) {
            val flushing = async(start = CoroutineStart.UNDISPATCHED) { session.flush() }
            opened.release(hold, flushing)
            flushed = flushing.await()
        }
        assertTrue(flushed && session.saved)
        assertEquals(100uL, store.tick(reference.id))
    }

    @Test
    fun `a backed-up town gets its revision once the autosave is written`() = checking {
        val owner = UUID.randomUUID()
        val opened = open("Backup", owner)
        val (session, store, reference) = opened
        val before = session.slots[0]
        val other = session.slots[1]
        val hold = Hold(session)
        var upload: TownUpload? = null
        opened.autosave(hold) {
            // Both wait for the autosave to write its file and the index.
            val uploading = async(start = CoroutineStart.UNDISPATCHED) { session.upload(before, owner, "Test") }
            session.deleteLocal(other)
            opened.release(hold, uploading)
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
        val (session, store, reference) = opened
        val hold = Hold(session, IOException("The disk is full."))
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
        val (session, store, reference) = opened
        val hold = Hold(session, IOException("The disk is full."))
        var flushed = false
        opened.autosave(hold) {
            // The player leaves the app while the autosave writes.
            val flushing = async(start = CoroutineStart.UNDISPATCHED) { session.flush() }
            opened.release(hold, flushing)
            flushed = flushing.await()
        }
        assertTrue(flushed && session.saved)
        assertNull(session.error)
        assertEquals(100uL, store.tick(reference.id))
    }

    @Test
    fun `a failed autosave that a newer autosave replaced shows no error`() = checking {
        val (session, store, reference) = open("Two")
        // The first write waits, then fails. The second writes and says so.
        val writes = AtomicInteger()
        val failing = CountDownLatch(1)
        val landed = CountDownLatch(1)
        session.autosaveWrite = { write ->
            if (writes.incrementAndGet() == 1) {
                check(failing.await(5, TimeUnit.SECONDS))
                throw IOException("The disk is full.")
            }
            write()
            landed.countDown()
        }
        session.play(Playback.Speed.FASTEST)
        session.play { deadline ->
            if (session.status?.tick == 199uL) {
                launch {
                    // The step to 200 begins the second autosave, which
                    // waits for the first write.
                    while (session.status?.tick != 200uL) delay(1.milliseconds)
                    session.playing = false
                    // Keep the queue here until the second write is on the
                    // disk. The first write's failure then arrives after it.
                    session.enqueue { check(landed.await(5, TimeUnit.SECONDS)) }
                    failing.countDown()
                }
            }
            deadline
        }
        session.waitForInput()
        assertEquals(2, writes.get())
        assertNull(session.error)
        assertTrue(session.saved)
        assertEquals(200uL, store.tick(reference.id))
    }

    @Test
    fun `every other file call waits for an autosave`() = checking {
        // The town backs up, so its autosave writes the index too.
        for (call in listOf("copy", "backup", "export", "import", "sandbox", "confirm")) {
            val opened = open(call, UUID.randomUUID())
            val (session, store, reference) = opened
            val (first, other) = session.slots
            val server = CloudServer()
            val cloud = if (call != "backup") null else cloud(forgetful) { server }.also {
                session.cloud = it
                it.signIn(session) { "example" }
                session.settle(it)
                assertNotNull(it.user)
            }
            val hold = Hold(session)
            opened.autosave(hold) {
                when (call) {
                    "copy" -> session.saveCopy("Copy")
                    "backup" -> session.setBackup(other.id, enabled = true)
                    "export" -> session.export(reference.id)
                    "import" -> session.load(Source.Import(river))
                    "sandbox" -> session.load(Source.Sandbox)
                    "confirm" -> session.confirm(first)
                }
                opened.release(hold)
            }
            if (cloud != null) session.settle(cloud) else session.settle()
            // The town and the index both hold the autosave, and what the
            // call changed.
            assertEquals(100uL, store.tick(reference.id), call)
            assertEquals(store.slots(), session.slots, call)
            when (call) {
                "copy" -> assertTrue(session.slots.any { it.title == "Copy" }, call)
                "backup" -> assertNotNull(session.slots.single { it.id == other.id }.backup, call)
                "export" -> assertContentEquals(store.raw(reference.id), session.document, call)
                "import" -> assertEquals(3, session.slots.size, call)
                "sandbox" -> assertTrue(session.sandbox, call)
                "confirm" -> assertTrue(session.slots[0].pending(first.backup!!.owner), call)
            }
        }
    }
}
