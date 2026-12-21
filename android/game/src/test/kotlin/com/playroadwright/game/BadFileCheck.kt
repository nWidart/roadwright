package com.playroadwright.game

import com.playroadwright.game.cloud.CloudResponse
import com.playroadwright.game.cloud.CloudSaves
import com.playroadwright.game.cloud.Supabase
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.text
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
    // What must not change: the open town, the list and the files.
    private class Kept(val session: Session, val store: TownStore, val game: ByteArray?) {
        val slots = store.slots()
        val files = contents()

        // Each file by name, with its bytes as a list so they compare by value.
        private fun contents() = store.directory.listFiles().orEmpty().associate { it.name to it.readBytes().toList() }

        suspend fun same(case: String) {
            assertContentEquals(game, session.game(), case)
            assertEquals(slots, store.slots(), case)
            assertEquals(slots, session.slots, case)
            assertEquals(files, contents(), case)
        }
    }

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
        val kept = Kept(session, store, session.game())
        for ((name, data, message) in cases) {
            session.refuses(name, message) { session.load(Source.Import(data)) }
            assertNotNull(session.map, name)
            kept.same(name)
        }
        // The town still plays and saves.
        session.step(10)
        session.save()
        session.settle()
        assertEquals(kept.slots, store.slots())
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
        val kept = Kept(session, store, session.game())
        val history = cloud.history
        for ((name, data, message) in cases) {
            session.refuses(name, message) { session.load(Source.Import(data)) }
            cloud.sync(session)
            session.settle(cloud)
            kept.same(name)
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
        val kept = Kept(session, store, session.game())
        val uploads = server.uploadCount()
        for ((name, data, message) in cases) {
            download = data
            var loaded = false
            session.refuses(name, message) {
                cloud.restore(backup, session) { loaded = true }
                cloud.waitForSync()
            }
            assertTrue(loaded, name)
            assertNull(cloud.notice, name)
            assertTrue(cloud.downloading == null && !cloud.busy, name)
            assertFalse(session.playing, name)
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
        val store = store("Towns")
        val other = store.add(river)
        store.create(StartMap.Classic(ClassicMap.HAMLET), "Sunny Hollow")
        val last = store.slots().first()
        // Opening the other town puts it first. Each case puts the list back.
        val index = File(store.directory, "towns.json")
        val order = index.readBytes()
        for ((name, data, message) in cases) {
            index.writeBytes(order)
            File(store.directory, "${last.file.text}.json").writeBytes(data)
            val session = Session(store, this, example = { river })
            val kept = Kept(session, store, null)
            session.refuses(name, message) { session.load(Source.Resume) }
            // No town is open, so the bar offers Saved games.
            assertTrue(session.map == null && session.status == null, name)
            kept.same(name)
            // A save with no town writes nothing.
            session.save()
            session.settle()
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

        // River crossing as the web game writes it, and its game.
        val town by lazy { Json.parseToJsonElement(river.decodeToString()).jsonObject }
        val game: ByteArray by lazy { Base64.getDecoder().decode(town.getValue("game").jsonPrimitive.content) }

        // River crossing with one field changed.
        fun changed(key: String, value: JsonPrimitive) = JsonObject(town + (key to value)).toString().encodeToByteArray()

        // River crossing with another game.
        fun withGame(bytes: ByteArray) = changed("game", JsonPrimitive(Base64.getEncoder().encodeToString(bytes)))

        // The game with one byte changed, which Rust's checksum must catch.
        // The first four bytes are the format number.
        fun flipped(at: Int) = withGame(game.copyOf().also { it[at] = (it[at].toInt() xor 0x01).toByte() })

        // Every bad file, with the message the player reads: files that
        // lost their end, have changed bytes or are no town at all, and a
        // town saved by a Roadwright whose save format is one ahead.
        val cases: List<Triple<String, ByteArray, String>> by lazy {
            val damaged = mapOf(
                "cut at half" to river.copyOf(river.size / 2),
                "cut before its last brace" to river.copyOf(river.size - 1),
                "the game cut at half" to withGame(game.copyOf(game.size / 2)),
                "its first brace changed" to river.copyOf().also { it[0] = '['.code.toByte() },
                "a byte that is not text" to river.copyOf().also { it[river.size / 2] = 0xFF.toByte() },
                "one more person" to changed("people", JsonPrimitive(town.getValue("people").jsonPrimitive.long + 1)),
                "a checksum byte flipped" to flipped(4),
                "a game byte flipped" to flipped(game.size / 2),
                "the last game byte flipped" to flipped(game.size - 1),
                "other JSON" to """{"hello":"world"}""".encodeToByteArray(),
                "plain text" to "River crossing, my best town".encodeToByteArray(),
                "binary" to Random(7).nextBytes(4096),
                "a picture" to byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 13, 10, 26, 10),
                "empty" to ByteArray(0),
            )
            val newer = withGame(game.copyOf().also {
                ByteBuffer.wrap(it).order(ByteOrder.LITTLE_ENDIAN).putInt((saveVersion() + 1u).toInt())
            })
            damaged.map { (name, data) -> Triple(name, data, DAMAGED) } + Triple("newer", newer, NEWER)
        }

        suspend fun Session.game() = ask { it.save() }

        // Run `action`, which must end in `message` for the player, and
        // clear the message.
        suspend fun Session.refuses(case: String, message: String, action: suspend () -> Unit) {
            action()
            waitForInput()
            assertEquals(message, error, case)
            error = null
        }
    }
}
