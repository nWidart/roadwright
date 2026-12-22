package com.playroadwright.game

import com.playroadwright.game.cloud.TownUpload
import com.playroadwright.game.scenery.SceneryReader
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Slot
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownError.Reason
import com.playroadwright.game.towns.TownFacts
import com.playroadwright.game.towns.TownStore
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

internal class EditError(reason: String = "") : Exception(reason.ifEmpty { "The town changed. Try the edit again." })

// One worker owns the game and all disk access. Its calls run one at a
// time, off the main thread, in the order the session makes them. It also
// decodes each new map, so the screen never waits for that. Only an
// autosave writes its file on another thread, so the next step need not
// wait for the disk.
internal class Worker(private val store: TownStore, private val example: () -> ByteArray?) {
    private val thread = Dispatchers.Default.limitedParallelism(1)
    private val reading = Dispatchers.IO.limitedParallelism(1)
    private var town: Town? = null
    // Reads the scenery of the open town's game.
    private var scenery: SceneryReader? = null
    // The town a sandbox replaced, while the sandbox is open.
    private var original: Town? = null
    // Held by every call that reads or writes the town files, and by an
    // autosave until its file is written. It lets callers in the order
    // they came, so the files change in the order the session asked.
    private val files = Mutex()
    // Where autosaves write. Closing the session does not stop a write.
    private val writes = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    // The number of the newest save on the disk, as the session numbers
    // its saves. Each write sets it as it lands, before the files are free.
    @Volatile
    var written = 0
        private set
    // Runs each autosave write, on the write's own thread. Tests hold a
    // write open here, make it fail, or note that it landed.
    @Volatile
    internal var autosaveWrite: (write: () -> Unit) -> Unit = { it() }

    private suspend fun <T> work(block: () -> T): T = withContext(thread) { block() }

    // The map of the open town as it is now.
    private fun paths(game: Game): MapPaths {
        val reader = scenery?.takeIf { it.game === game } ?: SceneryReader(game).also {
            scenery = it
            // The traffic on raised roads goes over the rest.
            game.enableRaisedTraffic()
        }
        return MapPaths(game.map(), reader.read())
    }

    private suspend fun <T> disk(block: () -> T): T = files.withLock { work(block) }

    // A new game or an import backs up to `owner`, when there is one.
    suspend fun load(source: Source, owner: UUID?): Triple<MapPaths, Status, Camera?> =
        disk { open(source, owner) }.also { (map) ->
            // The first map of a town is laid out on the main thread. Have
            // all it needs from Rust ready by then.
            map.scenery.prepare()
        }

    private fun open(source: Source, owner: UUID?): Triple<MapPaths, Status, Camera?> {
        val next = when (source) {
            Source.Resume -> store.resume() ?: return open(Source.Example, owner)
            is Source.New -> store.create(source.start, source.name, owner)
            Source.Example -> store.add(example() ?: throw TownError(Reason.DAMAGED))
            is Source.Open -> store.open(source.id)
            is Source.Import -> store.add(source.data, owner)
            is Source.Restore -> store.add(source.data)
            Source.Unlimited -> {
                val current = town ?: throw TownError(Reason.DAMAGED)
                val copy = Town.open(UUID.randomUUID(), current.export()).copy(name = "Unlimited buildings")
                copy.game.allowAllBuildings()
                store.add(copy.export())
            }
            is Source.AllTools -> store.practice(town ?: throw TownError(Reason.DAMAGED), source.name, source.freeBuild)
            Source.Sandbox -> {
                val current = town
                if (current == null || original != null) throw TownError(Reason.CHANGED)
                Town.sandbox(current.startMap).also { original = current }
            }
            Source.ExitSandbox -> (original ?: throw TownError(Reason.CHANGED)).also { original = null }
        }
        town = next
        return Triple(paths(next.game), next.game.advance(0u), next.camera)
    }

    suspend fun saveCopy(name: String, camera: Camera?, owner: UUID?): List<Slot> = disk {
        val current = town?.takeIf { original == null } ?: throw TownError(Reason.CHANGED)
        store.saveCopy(current.copy(camera = camera), name, owner)
        store.slots()
    }

    suspend fun deleteLocal(slot: Slot): List<Slot> = disk {
        if (slot.id == town?.id || original != null) throw TownError(Reason.CHANGED)
        store.deleteLocal(slot)
        store.slots()
    }

    suspend fun rename(name: String): List<Slot> = disk {
        town = store.rename(town ?: throw TownError(Reason.DAMAGED), name)
        store.slots()
    }

    suspend fun slots(): List<Slot> = disk { store.slots() }

    suspend fun raw(id: UUID): ByteArray = disk { store.raw(id) }

    // The list of towns asks this for each row. It does not hold up a step
    // or a save. It reads one town at a time, as a large one fills much of
    // the memory.
    suspend fun facts(slot: Slot): TownFacts? = withContext(reading) { store.facts(slot) }

    suspend fun size(slot: Slot): Long? = withContext(reading) { store.size(slot) }

    suspend fun look(slot: Slot): Pair<MapPaths, Camera?>? = withContext(reading) { store.look(slot) }

    suspend fun setBackup(id: UUID, owner: UUID, enabled: Boolean): List<Slot> = disk {
        store.setBackup(id, owner, enabled)
        store.slots()
    }

    suspend fun confirm(slot: Slot): List<Slot> = disk {
        store.confirm(slot)
        store.slots()
    }

    suspend fun upload(slot: Slot, owner: UUID, build: String): TownUpload? = disk { store.upload(slot, owner, build) }

    // The open town with this view, to save. Null in a sandbox or with no
    // town, where nothing is saved.
    private fun viewed(camera: Camera?): Town? = if (original != null) null else town?.copy(camera = camera)

    // `number` is the session's number for this save.
    suspend fun save(camera: Camera?, number: Int) = disk {
        viewed(camera)?.let {
            store.save(it)
            town = it
            written = number
        }
    }

    // An autosave while the town plays. Read the town here, then write its
    // file on another thread and answer at once with that write. It ends
    // with the failure, or null once the bytes are on the disk. `people`
    // comes from the status the session shows of this town, so Rust need
    // not build a whole status again. Null when nothing is saved, as in a
    // sandbox.
    suspend fun autosave(camera: Camera?, people: UInt, number: Int): Deferred<Exception?>? {
        val snapshot = work {
            val current = viewed(camera) ?: return@work null
            town = current
            current.snapshot(people)
        } ?: return null
        // Hold the files before answering, so that every later call that
        // reads or writes them waits for this write.
        files.lock()
        return writes.async {
            try {
                autosaveWrite {
                    store.save(snapshot)
                    written = number
                }
                null
            } catch (failure: Exception) {
                failure
            } finally {
                files.unlock()
            }
        }
    }

    // Make one change to the town and read back what the screen shows.
    // Every edit goes through here, so it can never meet a step or a save.
    suspend fun edit(change: (Game) -> Boolean): Pair<MapPaths, Status> = work {
        val game = town?.game ?: throw EditError()
        if (!change(game)) throw EditError()
        paths(game) to game.advance(0u)
    }

    // Ask the town something that leaves the map as it is, such as where a
    // street would go. Null when no town is open.
    suspend fun <T> ask(question: (Game) -> T): T? = work { town?.game?.let(question) }

    // Undo and Redo can be refused, as when a tile that was swapped back
    // would cut off another. Rust says why.
    suspend fun replay(redo: Boolean) = edit { (if (redo) it.redo() else it.undo()) || throw EditError(it.refusal()) }

    // The map only comes back when a building or a level changed it.
    suspend fun tick(buildings: UInt, level: UInt, steps: Int): Pair<Status, MapPaths?>? = work {
        val game = town?.game ?: return@work null
        val status = game.advance(steps.toUShort())
        status to if (status.buildings == buildings && status.level == level) null else paths(game)
    }
}
