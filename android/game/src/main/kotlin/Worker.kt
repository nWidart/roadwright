package com.playroadwright.game

import com.playroadwright.game.TownError.Reason
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

internal class EditError : Exception("The town changed. Try the edit again.")

// One worker owns the game and all disk access. Its calls run one at a
// time, off the main thread, in the order the session makes them. It also
// decodes each new map, so the screen never waits for that.
internal class Worker(private val store: TownStore, private val example: () -> ByteArray?) {
    private val thread = Dispatchers.Default.limitedParallelism(1)
    private var town: Town? = null
    // The town a sandbox replaced, while the sandbox is open.
    private var original: Town? = null

    private suspend fun <T> work(block: () -> T): T = withContext(thread) { block() }

    // A new game or an import backs up to `owner`, when there is one.
    suspend fun load(source: Source, owner: UUID? = null): Triple<MapPaths, Status, Camera?> = work { open(source, owner) }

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
                Town.create(current.startMap, "Sandbox").also {
                    it.game.unlockTools()
                    it.game.setFreeBuild(true)
                    original = current
                }
            }
            Source.ExitSandbox -> (original ?: throw TownError(Reason.CHANGED)).also { original = null }
        }
        town = next
        return Triple(MapPaths(next.game.map()), next.game.advance(0u), next.camera)
    }

    suspend fun saveCopy(name: String, camera: Camera?, owner: UUID? = null): List<Slot> = work {
        val current = town?.takeIf { original == null } ?: throw TownError(Reason.CHANGED)
        store.saveCopy(current.copy(camera = camera), name, owner)
        store.slots()
    }

    suspend fun deleteLocal(slot: Slot): List<Slot> = work {
        if (slot.id == town?.id || original != null) throw TownError(Reason.CHANGED)
        store.deleteLocal(slot)
        store.slots()
    }

    suspend fun rename(name: String): List<Slot> = work {
        town = store.rename(town ?: throw TownError(Reason.DAMAGED), name)
        store.slots()
    }

    suspend fun slots(): List<Slot> = work { store.slots() }

    suspend fun raw(id: UUID): ByteArray = work { store.raw(id) }

    suspend fun setBackup(id: UUID, owner: UUID, enabled: Boolean): List<Slot> = work {
        store.setBackup(id, owner, enabled)
        store.slots()
    }

    suspend fun confirm(slot: Slot): List<Slot> = work {
        store.confirm(slot)
        store.slots()
    }

    suspend fun upload(slot: Slot, owner: UUID, build: String): TownUpload? = work { store.upload(slot, owner, build) }

    suspend fun save(camera: Camera?) = work {
        if (original != null) return@work
        val current = town?.copy(camera = camera) ?: return@work
        store.save(current)
        town = current
    }

    // Make one change to the town and read back what the screen shows.
    // Every edit goes through here, so it can never meet a step or a save.
    suspend fun edit(change: (Game) -> Boolean): Pair<MapPaths, Status> = work {
        val game = town?.game ?: throw EditError()
        if (!change(game)) throw EditError()
        MapPaths(game.map()) to game.advance(0u)
    }

    // Ask the town something that leaves the map as it is, such as where a
    // street would go. Null when no town is open.
    suspend fun <T> ask(question: (Game) -> T): T? = work { town?.game?.let(question) }

    suspend fun replay(redo: Boolean) = edit { if (redo) it.redo() else it.undo() }

    // The map only comes back when a building or a level changed it.
    suspend fun tick(buildings: UInt, level: UInt, steps: Int): Pair<Status, MapPaths?>? = work {
        val game = town?.game ?: return@work null
        val status = game.advance(steps.toUShort())
        status to if (status.buildings == buildings && status.level == level) null else MapPaths(game.map())
    }
}
