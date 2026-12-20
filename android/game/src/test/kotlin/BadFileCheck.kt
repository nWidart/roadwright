package com.playroadwright.game

import java.io.ByteArrayInputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64
import java.util.UUID
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import uniffi.roadwright_native.saveVersion

// A bad town file fails cleanly from every way in: an import, an import
// that also backs up, a Download & Play and the town that opens at launch.
// The player reads a clear message. The open town, the list of towns and
// the folder stay as they were, and nothing goes to the cloud. Every file
// here is made from River crossing, as the web game writes it.
class BadFileCheck {
    // A file that has lost its end, has changed bytes or is no town at all.
    private val damaged: Map<String, ByteArray> by lazy {
        val town = Json.parseToJsonElement(river.decodeToString()).jsonObject
        val game = Base64.getDecoder().decode(town.getValue("game").jsonPrimitive.content)
        fun file(fields: Map<String, JsonPrimitive>) = JsonObject(town + fields).toString().encodeToByteArray()
        // The same file, with one byte of the game changed. Rust's checksum
        // must catch it. The first four bytes are the format number.
        fun flipped(at: Int) = file(mapOf("game" to JsonPrimitive(Base64.getEncoder().encodeToString(
            game.copyOf().also { it[at] = (it[at].toInt() xor 0x01).toByte() }))))
        val people = town.getValue("people").jsonPrimitive.long
        mapOf(
            "cut at half" to river.copyOf(river.size / 2),
            "cut before its last brace" to river.copyOf(river.size - 1),
            "the game cut at half" to file(mapOf("game" to JsonPrimitive(Base64.getEncoder().encodeToString(game.copyOf(game.size / 2))))),
            "its first brace changed" to river.copyOf().also { it[0] = '['.code.toByte() },
            "a byte that is not text" to river.copyOf().also { it[river.size / 2] = 0xFF.toByte() },
            "one more person" to file(mapOf("people" to JsonPrimitive(people + 1))),
            "a checksum byte flipped" to flipped(4),
            "a game byte flipped" to flipped(game.size / 2),
            "the last game byte flipped" to flipped(game.size - 1),
            "other JSON" to """{"hello":"world"}""".encodeToByteArray(),
            "plain text" to "River crossing, my best town".encodeToByteArray(),
            "binary" to Random(7).nextBytes(4096),
            "a picture" to byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 13, 10, 26, 10),
            "empty" to ByteArray(0),
        )
    }

    // River crossing, saved by a Roadwright whose save format is one ahead.
    private val newer: ByteArray by lazy {
        val town = Json.parseToJsonElement(river.decodeToString()).jsonObject
        val game = Base64.getDecoder().decode(town.getValue("game").jsonPrimitive.content)
        ByteBuffer.wrap(game).order(ByteOrder.LITTLE_ENDIAN).putInt((saveVersion() + 1u).toInt())
        JsonObject(town + ("game" to JsonPrimitive(Base64.getEncoder().encodeToString(game)))).toString().encodeToByteArray()
    }

    // Every bad file, with the message the player reads.
    private val cases: List<Triple<String, ByteArray, String>> by lazy {
        damaged.map { (name, data) -> Triple(name, data, DAMAGED) } + Triple("newer", newer, NEWER)
    }

    // What must not change: the open town, the list and the files.
    private class Kept(val session: Session, val store: TownStore) {
        val slots = store.slots()
        val files = contents()

        // Each file by name, with its bytes as a list so they compare by value.
        private fun contents() = store.directory.listFiles().orEmpty().associate { it.name to it.readBytes().toList() }

        suspend fun same(case: String) {
            assertEquals(slots, store.slots(), case)
            assertEquals(slots, session.slots, case)
            assertEquals(files, contents(), case)
        }
    }

    private suspend fun Session.game() = ask { it.save() }

    @Test
    fun `the file is refused for what it is`() {
        for ((name, data, message) in cases) {
            val refused = runCatching { Town.open(UUID.randomUUID(), data) }.exceptionOrNull()
            assertTrue(refused is TownError, "$name: ${refused?.javaClass}")
            assertEquals(message, refused.message, name)
        }
    }

    @Test
    fun `an import leaves the open town and the list as they were`() = checking {
        val store = store("Towns")
        store.add(river)
        store.create(StartMap.Classic(ClassicMap.HAMLET), "Sunny Hollow")
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        val game = session.game()
        val kept = Kept(session, store)
        for ((name, data, message) in cases) {
            session.load(Source.Import(data))
            session.waitForInput()
            assertEquals(message, session.error, name)
            session.error = null
            assertContentEquals(game, session.game(), name)
            assertEquals("Sunny Hollow", session.slots.first().title, name)
            assertNotNull(session.map, name)
            assertFalse(session.loading, name)
            kept.same(name)
        }
        // The town still plays and saves.
        session.step(10)
        session.save()
        session.settle()
        assertEquals(kept.slots, store.slots())
    }

    // A town file past the import limit never reaches the session. Here it
    // is River crossing with spaces at the end, which would otherwise open.
    @Test
    fun `a file over the import limit is refused before it is read in full`() {
        val padded = river + ByteArray(TownStore.IMPORT_LIMIT + 1 - river.size) { ' '.code.toByte() }
        Town.open(UUID.randomUUID(), padded)
        for (size in listOf(padded.size.toLong(), null)) {
            var read = 0
            val input = object : ByteArrayInputStream(padded) {
                override fun read(b: ByteArray, off: Int, len: Int) = super.read(b, off, len).also { if (it > 0) read += it }
            }
            val refused = runCatching { readTownFile(input, size) }.exceptionOrNull()
            assertEquals("Choose a town file smaller than 16 MiB.", refused?.message)
            assertEquals(TownError.Reason.IMPORT_TOO_LARGE, (refused as TownError).reason)
            // A size the sending app gives stops it before the first byte.
            if (size != null) assertEquals(0, read)
        }
    }

    // Upload file is the same import while signed in: the new town would
    // back up to the account. A bad file makes no town, so nothing waits
    // to upload and nothing is sent.
    @Test
    fun `an import while signed in sends nothing`() = checking {
        val store = store("Towns")
        store.add(river)
        val server = CloudServer()
        val cloud = cloud(forgetful) { server }
        val session = session(store, cloud)
        session.load(Source.Resume)
        session.settle(cloud)
        cloud.signIn(session) { "example" }
        session.settle(cloud)
        assertNotNull(cloud.user)
        val game = session.game()
        val kept = Kept(session, store)
        val history = cloud.history
        for ((name, data, message) in cases) {
            session.load(Source.Import(data))
            session.waitForInput()
            assertEquals(message, session.error, name)
            session.error = null
            cloud.sync(session)
            session.settle(cloud)
            assertContentEquals(game, session.game(), name)
            kept.same(name)
            assertTrue(store.slots().none { it.backup != null }, name)
            assertEquals(0, server.uploadCount(), name)
            assertEquals(history, cloud.history, name)
            assertNull(cloud.notice, name)
        }
        // A good file still imports, and backs up.
        session.load(Source.Import(river))
        session.settle(cloud)
        assertEquals(1, server.uploadCount())
    }

    // The server hands back a bad file for a backup it lists. Download &
    // Play shows why it cannot open, and nothing else changes.
    @Test
    fun `a bad download opens nothing`() = checking {
        val store = store("Towns")
        store.add(river)
        val server = CloudServer()
        var download: ByteArray? = null
        val cloud = CloudSaves(
            Supabase { request ->
                val bad = download
                if (request.method == "GET" && bad != null) CloudResponse(200, bad) else server.respond(request)
            },
            forgetful, this, "Android check",
        )
        val session = session(store, cloud)
        session.load(Source.Resume)
        session.settle(cloud)
        cloud.signIn(session) { "example" }
        session.settle(cloud)
        session.setBackup(session.slots[0].id, enabled = true)
        session.settle(cloud)
        val backup = cloud.history.single()
        val game = session.game()
        val kept = Kept(session, store)
        val uploads = server.uploadCount()
        for ((name, data, message) in cases) {
            download = data
            var loaded = false
            cloud.restore(backup, session) { loaded = true }
            cloud.waitForSync()
            session.waitForInput()
            assertTrue(loaded, name)
            assertEquals(message, session.error, name)
            session.error = null
            assertNull(cloud.notice, name)
            assertTrue(cloud.downloading == null && !cloud.busy && !session.playing, name)
            assertContentEquals(game, session.game(), name)
            kept.same(name)
            assertEquals(uploads, server.uploadCount(), name)
            assertEquals(listOf(backup), cloud.history, name)
        }
        // The same backup, as the server holds it, still opens and plays.
        download = null
        cloud.restore(backup, session) {}
        session.settle(cloud)
        assertTrue(session.playing && session.slots.size == kept.slots.size + 1)
        session.playing = false
    }

    // The town that opens at launch is bad. The player reads why, and the
    // bar offers Saved games. The list stays, in its order, and the bad
    // file stays on disk, to export. Another town still opens.
    @Test
    fun `a bad town at launch keeps the list and the file`() = checking {
        for ((name, data, message) in cases) {
            val store = store(UUID.randomUUID().toString())
            val other = store.add(river)
            val last = store.create(StartMap.Classic(ClassicMap.HAMLET), "Sunny Hollow")
            val file = File(store.directory, "${store.slots().first().file.text}.json")
            file.writeBytes(data)
            val session = Session(store, this, example = { river })
            val kept = Kept(session, store)
            session.load(Source.Resume)
            session.waitForInput()
            assertEquals(message, session.error, name)
            session.error = null
            // No town is open, so the bar offers Saved games.
            assertTrue(session.map == null && session.status == null && !session.loading, name)
            assertEquals(listOf(last.id, other.id), session.slots.map { it.id }, name)
            kept.same(name)
            // A save or a camera move with no town writes nothing.
            session.save()
            session.settle()
            assertContentEquals(data, file.readBytes(), name)
            session.export(last.id)
            session.settle()
            assertContentEquals(data, session.document, name)
            session.load(Source.Open(other.id))
            session.settle()
            assertEquals(other.id, session.slots.first().id, name)
            assertNotNull(session.map, name)
            assertContentEquals(data, store.raw(last.id), name)
            // Opening the other town reorders the list, so only the names stay.
            assertEquals(kept.files.keys, store.directory.list().orEmpty().toSet(), name)
        }
    }

    private companion object {
        const val DAMAGED = "This town could not be opened. Check the original file."
        const val NEWER = "This town needs a newer version of Roadwright."
    }
}
