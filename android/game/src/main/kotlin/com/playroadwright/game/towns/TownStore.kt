package com.playroadwright.game.towns

import com.playroadwright.game.MapPaths
import com.playroadwright.game.cloud.TownUpload
import com.playroadwright.game.scenery.SceneryReader
import com.playroadwright.game.towns.TownError.Reason
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption
import java.time.Instant
import java.util.Base64
import java.util.UUID
import kotlin.math.roundToLong
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.classicTown
import uniffi.roadwright_native.openTown
import uniffi.roadwright_native.saveVersion
import uniffi.roadwright_native.TownFileNotes
import uniffi.roadwright_native.townFileNotes

data class Camera(val x: Double, val y: Double, val zoom: Double) {
    // What a town file can hold: a real place and a zoom above zero.
    val placed: Boolean get() = x.isFinite() && y.isFinite() && zoom.isFinite() && zoom > 0

    // The map maths adds its own ways to make a camera here.
    companion object
}

class TownError(val reason: Reason) : Exception(reason.message) {
    enum class Reason(val message: String) {
        DAMAGED("This town could not be opened. Check the original file."),
        NEWER("This town needs a newer version of Roadwright."),
        TOO_LARGE("Choose a town file smaller than 64 MiB."),
        IMPORT_TOO_LARGE("Choose a town file smaller than ${TownStore.IMPORT_LIMIT / MIB} MiB."),
        INVALID_NAME("Enter a town name up to 48 characters long."),
        DUPLICATE_NAME("Choose a name that isn’t already in Towns."),
        CHANGED("This save is active or has changed. Check Towns and try again."),
    }
}

// The JSON the web game exports and reads. Anything it would never write
// is a damaged file.
private class TownFile(
    // The seed of a made-up map. Null for the hamlet and its scenarios.
    val seed: UInt?,
    // Null when the web game should fit the town to the screen.
    val camera: Camera?,
    val name: String?,
    val people: UInt,
    val designs: List<Int>?,
    val boarding: List<UInt>?,
    val game: ByteArray,
) {
    companion object {
        fun read(data: ByteArray): TownFile? = try {
            val file = Json.parseToJsonElement(data.decodeToString(throwOnInvalidSequence = true)) as JsonObject
            val map = file.getValue("map") as JsonPrimitive
            val name = file.optional("name")?.text()
            require((name?.length ?: 0) <= Town.NAME_LIMIT)
            val text = file.getValue("game").text()
            val game = Base64.getDecoder().decode(text)
            // Room for the format number, and no loose ends after the last byte.
            require(game.size >= 4 && Base64.getEncoder().encodeToString(game) == text)
            TownFile(
                seed = if (map.isString && map.content == "hamlet") null else map.number { toUIntOrNull() },
                camera = file.optional("camera", required = true)?.let { placed ->
                    val (x, y, zoom) = listOf("x", "y", "zoom").map {
                        (placed as JsonObject).getValue(it).number { toDoubleOrNull() }
                    }
                    Camera(x, y, zoom).also { require(it.placed) }
                },
                name = name,
                people = file.getValue("people").number { toUIntOrNull() },
                designs = file.optional("designs")?.let { list -> (list as JsonArray).map { it.number { toIntOrNull() } } },
                boarding = file.optional("boarding")?.let { list -> (list as JsonArray).map { it.number { toUIntOrNull() } } },
                game = game,
            )
        } catch (_: Exception) {
            null
        }

        // Null for a field that holds null, and for a missing one that may be missing.
        private fun JsonObject.optional(key: String, required: Boolean = false) =
            (if (required) getValue(key) else get(key)).takeUnless { it is JsonNull }

        private fun JsonElement.text(): String {
            val value = this as JsonPrimitive
            require(value.isString)
            return value.content
        }

        // A number in quotes is text. The web game would refuse it too.
        private fun <T : Any> JsonElement.number(parse: String.() -> T?): T {
            val value = this as JsonPrimitive
            require(!value.isString)
            return requireNotNull(value.content.parse())
        }
    }
}

// A save starts with its format number.
internal fun saveFormat(save: ByteArray): UInt = ByteBuffer.wrap(save).order(ByteOrder.LITTLE_ENDIAN).int.toUInt()

class Town private constructor(
    val id: UUID,
    // The game is shared. A copy of the town plays the same game.
    val game: Game,
    val name: String?,
    val camera: Camera?,
    private val seed: UInt?,
) {
    val startMap: StartMap
        get() {
            if (seed != null) return StartMap.Seed(seed)
            val scenario = game.scenarioName()
            return StartMap.Classic(ClassicMap.entries.find { it.scenario == scenario } ?: ClassicMap.HAMLET)
        }

    val mapTitle: String get() = startMap.title

    fun copy(name: String? = this.name, camera: Camera? = this.camera) = Town(id, game, name, camera, seed)

    fun export(): ByteArray = snapshot().encode()

    // What the file of this town holds, read from the game. Only this
    // reads the game: turning it into bytes can happen on another thread.
    // A caller that already holds the town's status passes its `people`,
    // so Rust need not build a whole status again.
    internal fun snapshot(people: UInt = game.advance(0u).people) = TownSnapshot(
        id, game.boarding(), camera, game.designs(), game.save(), seed, name, people,
    )

    companion object {
        // Counted like the web game does, in UTF-16 units.
        const val NAME_LIMIT = 48

        // Whether a name, trimmed, may name a town.
        fun fits(title: String) = title.isNotEmpty() && title.length <= NAME_LIMIT

        fun create(start: StartMap, name: String): Town {
            if (name.length > NAME_LIMIT) throw TownError(Reason.INVALID_NAME)
            return when (start) {
                // A numbered map plays by the rules of made-up towns, as on the web.
                is StartMap.Seed -> Town(UUID.randomUUID(), Game.generated(start.seed), name, null, start.seed)
                is StartMap.Classic -> {
                    val scenario = start.map.takeUnless { it == ClassicMap.HAMLET }?.scenario
                    val game = classicTown(scenario) ?: throw TownError(Reason.DAMAGED)
                    Town(UUID.randomUUID(), game, name, null, null)
                }
            }
        }

        // An empty copy of the map to try things out on, with every tool
        // and free roads. The rules of made-up towns are not for it.
        fun sandbox(start: StartMap): Town {
            val town = when (start) {
                is StartMap.Seed -> Town(UUID.randomUUID(), Game(start.seed), "Sandbox", null, start.seed)
                is StartMap.Classic -> create(start, "Sandbox")
            }
            town.game.unlockTools()
            town.game.setFreeBuild(true)
            return town
        }

        // The bytes are already in memory when the size is checked here.
        // Whoever reads a file must stop at TownStore.LIMIT + 1 bytes. A
        // file from another app is read with readTownFile, which stops
        // at TownStore.IMPORT_LIMIT.
        fun open(id: UUID, data: ByteArray): Town {
            if (data.size > TownStore.LIMIT) throw TownError(Reason.TOO_LARGE)
            val file = TownFile.read(data) ?: throw TownError(Reason.DAMAGED)
            val version = saveFormat(file.game)
            if (version > saveVersion()) throw TownError(Reason.NEWER)
            // The save does not say which rules it plays by. The number of
            // its map does, as in the web's app/src/towns/file.ts. A town
            // with every tool keeps its own rules: Rust sees that itself.
            val game = openTown(
                file.game, file.people, file.designs.orEmpty(), file.boarding.orEmpty(), generated = file.seed != null)
                ?: throw TownError(Reason.DAMAGED)
            return Town(id, game, file.name, file.camera, file.seed)
        }
    }
}

// A town as its file will hold it, read from the game. `encode` makes
// the bytes of the file and needs no game.
internal class TownSnapshot(
    val id: UUID,
    private val boarding: List<UInt>,
    private val camera: Camera?,
    private val designs: List<Int>,
    private val game: ByteArray,
    private val seed: UInt?,
    private val name: String?,
    private val people: UInt,
) {
    fun encode(): ByteArray {
        // Keys in the order iOS sorts them. The bytes can still differ from
        // iOS: Kotlin writes 250.0 where Swift writes 250.
        val file = buildJsonObject {
            put("boarding", JsonArray(boarding.map { JsonPrimitive(it.toLong()) }))
            // Use an explicit null when the web game should fit the town to the
            // screen. A camera that is nowhere goes the same way: no reader
            // opens a file with one, and the town must still be saved.
            put("camera", camera?.takeIf { it.placed }?.let {
                buildJsonObject {
                    put("x", it.x)
                    put("y", it.y)
                    put("zoom", it.zoom)
                }
            } ?: JsonNull)
            put("designs", JsonArray(designs.map(::JsonPrimitive)))
            put("game", Base64.getEncoder().encodeToString(game))
            put("map", seed?.let { JsonPrimitive(it.toLong()) } ?: JsonPrimitive("hamlet"))
            name?.let { put("name", it) }
            put("people", people.toLong())
        }
        val data = file.toString().encodeToByteArray()
        if (data.size > TownStore.LIMIT) throw TownError(Reason.TOO_LARGE)
        return data
    }
}

// iOS writes identifiers in capitals, in the index and in file names.
internal val UUID.text: String get() = toString().uppercase()

internal object UuidText : KSerializer<UUID> {
    override val descriptor = PrimitiveSerialDescriptor("UUID", PrimitiveKind.STRING)
    override fun serialize(encoder: Encoder, value: UUID) = encoder.encodeString(value.text)
    override fun deserialize(decoder: Decoder): UUID = UUID.fromString(decoder.decodeString())
}

// iOS writes a date as seconds since the start of 2001. Keep whole
// milliseconds so a date reads back as it was written.
internal object AppleDate : KSerializer<Instant> {
    private const val START = 978_307_200_000
    override val descriptor = PrimitiveSerialDescriptor("Date", PrimitiveKind.DOUBLE)
    override fun serialize(encoder: Encoder, value: Instant) =
        encoder.encodeDouble((value.toEpochMilli() - START) / 1000.0)
    override fun deserialize(decoder: Decoder): Instant =
        Instant.ofEpochMilli((decoder.decodeDouble() * 1000).roundToLong() + START)
}

// The link from a slot to its cloud backup. Each save of a linked town is
// a new revision, which waits until the server holds it.
@Serializable
data class BackupLink(
    @Serializable(UuidText::class) val owner: UUID,
    @Serializable(UuidText::class) val id: UUID = UUID.randomUUID(),
    @Serializable(UuidText::class) val revision: UUID = UUID.randomUUID(),
    val uploaded: Boolean = false,
)

@Serializable
data class Slot(
    @Serializable(UuidText::class) val id: UUID,
    val title: String,
    @Serializable(AppleDate::class) val created: Instant? = null,
    val mapTitle: String? = null,
    val backup: BackupLink? = null,
    @Serializable(UuidText::class) val revision: UUID? = null,
) {
    // Legacy slots use the slot ID as their filename.
    val file: UUID get() = revision ?: id

    fun pending(owner: UUID) = backup?.owner == owner && !backup.uploaded

    val filename: String get() = title.replace(unsafeInFilename, "_")
}

// The people of a saved town, or null when its file says nothing of them,
// and the size of the file in bytes. `read` is false for a file that was too
// large to look into.
data class TownFacts(val people: UInt?, val bytes: Long, val read: Boolean = true) {
    @Serializable
    internal class People(val people: UInt)

    // The words of the list of towns. They leave out the people of a file
    // that was not read.
    val notes: TownFileNotes
        get() = townFileNotes(people, bytes.toULong()).let { if (read) it else it.copy(people = "") }
}

private val unsafeInFilename = Regex("""[^\p{L}\p{N} _-]""")

class TownStore(val directory: File) {
    private val index get() = File(directory, "towns.json")
    private fun path(id: UUID) = File(directory, "${id.text}.json")

    fun slots(): List<Slot> = if (index.exists()) json.decodeFromString(index.readText()) else emptyList()

    fun resume(): Town? {
        val first = slots().firstOrNull() ?: return null
        return Town.open(first.id, raw(first.id))
    }

    fun raw(id: UUID): ByteArray {
        val slot = slots().find { it.id == id } ?: throw TownError(Reason.DAMAGED)
        return path(slot.file).readBytes()
    }

    // What the file of a town says about itself, or null when it is gone. A
    // save puts a whole new file in place, so this can run beside one. Towns
    // may grow to LIMIT, but a list need not fill the memory with one.
    fun facts(slot: Slot): TownFacts? {
        val file = path(slot.file)
        val large = TownFacts(null, file.length(), read = false)
        if (large.bytes > IMPORT_LIMIT) return large
        return try {
            val data = file.readBytes()
            TownFacts(people(data.decodeToString()), data.size.toLong())
        } catch (_: IOException) {
            null
        } catch (_: OutOfMemoryError) {
            // The open town may leave too little room for another one.
            large
        }
    }

    // The map of a saved town and where the player left it, to draw its
    // picture. Null when its file is gone, broken or too large to open beside
    // the town that is open.
    suspend fun look(slot: Slot): Pair<MapPaths, Camera?>? {
        val file = path(slot.file)
        if (file.length() > IMPORT_LIMIT) return null
        return try {
            val town = Town.open(slot.id, file.readBytes())
            // The game closes again, so work out all that the map asks of it.
            town.game.use { game -> MapPaths(game.map(), SceneryReader(game).read().also { it.prepare() }) } to town.camera
        } catch (_: IOException) {
            null
        } catch (_: TownError) {
            null
        } catch (_: OutOfMemoryError) {
            null
        }
    }

    // The size of the file of a town, or null when it is gone.
    fun size(slot: Slot): Long? = path(slot.file).length().takeIf { it > 0 }

    private fun people(town: String): UInt? = try {
        json.decodeFromString<TownFacts.People>(town).people
    } catch (_: IllegalArgumentException) {
        null
    }

    fun open(id: UUID): Town {
        val town = Town.open(id, raw(id))
        val all = slots()
        val selected = all.find { it.id == id } ?: throw TownError(Reason.CHANGED)
        writeIndex(listOf(selected) + (all - selected))
        return town
    }

    fun create(start: StartMap, name: String, owner: UUID? = null): Town {
        val title = name.trim().ifEmpty { start.suggestedName(slots()) }
        return add(Town.create(start, title).export(), owner)
    }

    fun add(data: ByteArray, owner: UUID? = null): Town = insert(data, owner, after = null)

    // A copy of the open town with every tool, tile and building, saved
    // as a town of its own. Free build makes roads and buses free.
    fun practice(town: Town, name: String, freeBuild: Boolean): Town {
        val title = checkedName(name)
        val all = slots()
        if (all.firstOrNull()?.id != town.id) throw TownError(Reason.CHANGED)
        if (all.containsName(title)) throw TownError(Reason.DUPLICATE_NAME)
        // The game is shared. Reopen the bytes before changing the rules.
        val copy = Town.open(UUID.randomUUID(), town.export()).copy(name = title)
        copy.game.unlockTools()
        copy.game.setFreeBuild(freeBuild)
        return add(copy.export())
    }

    fun saveCopy(town: Town, name: String, owner: UUID? = null) {
        insert(town.copy(name = checkedName(name)).export(), owner, after = town.id)
    }

    // Write a readable file before publishing the slot. Copies go behind the active town.
    private fun insert(data: ByteArray, owner: UUID?, after: UUID?): Town {
        val town = Town.open(UUID.randomUUID(), data)
        val all = slots().toMutableList()
        val name = town.name?.trim().orEmpty()
        if (after != null) {
            if (all.firstOrNull()?.id != after) throw TownError(Reason.CHANGED)
            if (all.containsName(name)) throw TownError(Reason.DUPLICATE_NAME)
        }
        val slot = Slot(
            id = town.id, title = name.ifEmpty { town.mapTitle },
            created = Instant.ofEpochMilli(System.currentTimeMillis()), mapTitle = town.mapTitle,
            backup = owner?.let(::BackupLink),
        )
        all.add(if (after == null) 0 else 1, slot)
        Files.createDirectories(directory.toPath())
        path(town.id).replace(data)
        try {
            writeIndex(all)
        } catch (error: Exception) {
            path(town.id).delete()
            throw error
        }
        return town
    }

    fun deleteLocal(slot: Slot) {
        val all = slots().toMutableList()
        val i = all.indexOf(slot)
        if (i < 1 || all.first().id == slot.id) throw TownError(Reason.CHANGED)
        all.removeAt(i)
        if (all.any { it.file == slot.file }) throw TownError(Reason.DAMAGED)
        // A failed index write must never leave a listed town without its file.
        writeIndex(all)
        try {
            // Only remove the file. A folder in its place must stay.
            val file = path(slot.file).toPath()
            if (Files.isDirectory(file, LinkOption.NOFOLLOW_LINKS)) throw IOException("$file is a folder")
            Files.deleteIfExists(file)
        } catch (error: IOException) {
            all.add(i, slot)
            writeIndex(all)
            throw error
        }
    }

    private fun checkedName(name: String): String {
        val title = name.trim()
        if (!Town.fits(title)) throw TownError(Reason.INVALID_NAME)
        return title
    }

    fun rename(town: Town, name: String): Town {
        val title = checkedName(name)
        val updated = town.copy(name = title)
        save(updated, title)
        return updated
    }

    fun save(town: Town, title: String? = null) = save(town.snapshot(), title)

    // Save a town read earlier, as `save` does. It needs no game, so it
    // can run on a thread of its own.
    internal fun save(snapshot: TownSnapshot, title: String? = null) {
        val all = slots().toMutableList()
        val i = all.indexOfFirst { it.id == snapshot.id }
        if (i < 0) throw TownError(Reason.DAMAGED)
        val slot = all[i]
        val prior = path(slot.file)
        val data = snapshot.encode()
        if (slot.backup == null && title == null) {
            prior.replace(data)
            return
        }
        if (title == null && runCatching { prior.readBytes() }.getOrNull().contentEquals(data)) return

        // Publish the revision and its upload state together, after writing the file.
        val revision = UUID.randomUUID()
        all[i] = slot.copy(
            title = title ?: slot.title, revision = revision,
            backup = slot.backup?.copy(revision = revision, uploaded = false),
        )
        val next = path(revision)
        next.replace(data)
        try {
            writeIndex(all)
        } catch (error: Exception) {
            next.delete()
            throw error
        }
        prior.delete()
    }

    private fun writeIndex(all: List<Slot>) = index.replace(json.encodeToString(all).encodeToByteArray())

    // Link a town to the owner's backups, or unlink it. Another account's
    // link stays. A town links only when its file opens.
    fun setBackup(id: UUID, owner: UUID, enabled: Boolean) {
        val all = slots().toMutableList()
        val i = all.indexOfFirst { it.id == id }
        if (i < 0) throw TownError(Reason.DAMAGED)
        if (enabled) {
            if (all[i].backup != null) return
            Town.open(id, raw(id))
            all[i] = all[i].copy(backup = BackupLink(owner))
        } else {
            if (all[i].backup?.owner != owner) return
            all[i] = all[i].copy(backup = null)
        }
        writeIndex(all)
    }

    // The revision to upload, or null when the slot no longer waits for
    // this owner as it was: an edit, a relink or a stopped backup.
    fun upload(slot: Slot, owner: UUID, build: String): TownUpload? {
        val link = slot.backup
        if (!slot.pending(owner) || link == null || slot !in slots()) return null
        return TownUpload(slot, link, path(slot.file).readBytes(), build)
    }

    // The server holds this revision. A receipt for a slot that has since
    // changed or gone does nothing.
    fun confirm(slot: Slot) {
        val all = slots().toMutableList()
        val i = all.indexOf(slot)
        if (i < 0) return
        all[i] = slot.copy(backup = slot.backup?.copy(uploaded = true))
        writeIndex(all)
    }

    companion object {
        // The largest town the app saves and opens from its own files, as
        // on iOS and the web.
        const val LIMIT = 64 * MIB

        // The largest town file the app takes from another app. Reading
        // one holds about four copies of it at once, and many phones give
        // an app less than 256 MiB: the emulator the app is tested on
        // gives 192. The largest playtest town, level 100, is under 1 MiB.
        const val IMPORT_LIMIT = 16 * MIB

        // Leave out empty fields and ignore new ones, as the iOS index does.
        private val json = Json {
            ignoreUnknownKeys = true
            explicitNulls = false
            encodeDefaults = true
        }

        // Write a draft beside the file and sync it, then move it over the
        // file. The old file is never half written, and the new one never
        // takes its place before its bytes are on the disk. The move itself
        // is not synced, so the last save can still be lost with the power.
        private fun File.replace(data: ByteArray) {
            val draft = Files.createTempFile(parentFile.toPath(), name, ".tmp")
            try {
                FileChannel.open(draft, StandardOpenOption.WRITE).use { channel ->
                    val bytes = ByteBuffer.wrap(data)
                    while (bytes.hasRemaining()) channel.write(bytes)
                    channel.force(true)
                }
                Files.move(draft, toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            } finally {
                // After the move there is no draft left. After any failure there is.
                Files.deleteIfExists(draft)
            }
        }
    }
}

private const val MIB = 1024 * 1024

// Read a town file of `size` bytes, or of a size nobody knows. Stop as
// soon as it holds more than `limit` bytes and throw IMPORT_TOO_LARGE,
// so a huge file never fills the memory. The parts are joined once at
// the end, so the reader never holds more than twice the file.
fun readTownFile(input: InputStream, size: Long? = null, limit: Int = TownStore.IMPORT_LIMIT): ByteArray {
    if (size != null && size > limit) throw TownError(Reason.IMPORT_TOO_LARGE)
    val parts = mutableListOf<ByteArray>()
    var total = 0
    while (true) {
        val part = ByteArray(64 * 1024)
        var filled = 0
        while (filled < part.size) {
            val count = input.read(part, filled, part.size - filled)
            if (count < 0) break
            filled += count
        }
        total += filled
        if (total > limit) throw TownError(Reason.IMPORT_TOO_LARGE)
        parts += if (filled == part.size) part else part.copyOf(filled)
        if (filled < part.size) break
    }
    val data = ByteArray(total)
    var at = 0
    for (part in parts) {
        part.copyInto(data, at)
        at += part.size
    }
    return data
}
