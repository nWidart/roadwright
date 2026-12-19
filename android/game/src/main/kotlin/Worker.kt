package com.playroadwright.game

import com.playroadwright.game.TownError.Reason
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.TownMap

internal class EditError : Exception("The town changed. Try the edit again.")

// One worker owns the game and all disk access. Its calls run one at a
// time, off the main thread, in the order the session makes them.
internal class Worker(private val store: TownStore, private val example: () -> ByteArray?) {
    private val thread = Dispatchers.Default.limitedParallelism(1)
    private var town: Town? = null

    private suspend fun <T> work(block: () -> T): T = withContext(thread) { block() }

    suspend fun load(source: Source): Triple<TownMap, Status, Camera?> = work { open(source) }

    private fun open(source: Source): Triple<TownMap, Status, Camera?> {
        val next = when (source) {
            Source.Resume -> store.resume() ?: return open(Source.Example)
            is Source.New -> store.create(source.start, source.name)
            Source.Example -> store.add(example() ?: throw TownError(Reason.DAMAGED))
            is Source.Open -> store.open(source.id)
            is Source.Import -> store.add(source.data)
        }
        town = next
        return Triple(next.game.map(), next.game.advance(0u), next.camera)
    }

    suspend fun saveCopy(name: String, camera: Camera?): List<Slot> = work {
        val current = town ?: throw TownError(Reason.CHANGED)
        store.saveCopy(current.copy(camera = camera), name)
        store.slots()
    }

    suspend fun deleteLocal(slot: Slot): List<Slot> = work {
        if (slot.id == town?.id) throw TownError(Reason.CHANGED)
        store.deleteLocal(slot)
        store.slots()
    }

    suspend fun rename(name: String): List<Slot> = work {
        town = store.rename(town ?: throw TownError(Reason.DAMAGED), name)
        store.slots()
    }

    suspend fun slots(): List<Slot> = work { store.slots() }

    suspend fun raw(id: UUID): ByteArray = work { store.raw(id) }

    suspend fun save(camera: Camera?) = work {
        val current = town?.copy(camera = camera) ?: return@work
        store.save(current)
        town = current
    }

    // Make one change to the town and read back what the screen shows.
    // Every edit goes through here, so it can never meet a step or a save.
    suspend fun edit(change: (Game) -> Boolean): Pair<TownMap, Status> = work {
        val game = town?.game ?: throw EditError()
        if (!change(game)) throw EditError()
        game.map() to game.advance(0u)
    }

    suspend fun replay(redo: Boolean) = edit { if (redo) it.redo() else it.undo() }

    // The map only comes back when a building or a level changed it.
    suspend fun tick(buildings: UInt, level: UInt, steps: Int): Pair<Status, TownMap?>? = work {
        val game = town?.game ?: return@work null
        val status = game.advance(steps.toUShort())
        status to if (status.buildings == buildings && status.level == level) null else game.map()
    }
}
