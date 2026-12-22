package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.bounds
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import java.io.File
import java.nio.file.Files
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.LevelUpWindow
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.TownMap

// What the Swift host checks get on their command line. scripts/android.sh
// writes the first with the web game and reads the others back with it.

// River crossing, as the web game exports it.
internal val river: ByteArray by lazy {
    val town = File(System.getProperty("roadwright.town"))
    check(town.exists()) { "Run scripts/android.sh first. It writes $town." }
    town.readBytes()
}

// A made-up town as it grows, from android/grown.mjs, such as "level-2".
internal fun grown(name: String): ByteArray =
    File(System.getProperty("roadwright.town")).resolveSibling("grown/$name.json").readBytes()

// A file beside the edited town, for the web game to read.
internal fun output(suffix: String = ""): File =
    File(System.getProperty("roadwright.output") + suffix).also { it.parentFile.mkdirs() }

// One check: a folder of its own and one thread for its sessions, as the
// Swift checks have the main actor.
internal class Checking(val root: File, scope: CoroutineScope) : CoroutineScope by scope {
    fun store(name: String) = TownStore(root.resolve(name))
    fun session(store: TownStore) = Session(store, this)
}

internal fun checking(body: suspend Checking.() -> Unit) = runBlocking {
    val root = Files.createTempDirectory("roadwright").toFile()
    val scope = CoroutineScope(coroutineContext + Job())
    try {
        Checking(root, scope).body()
    } finally {
        scope.cancel()
        root.deleteRecursively()
    }
}

internal suspend fun Session.settle() {
    waitForScreen()
    assertNull(error)
}

// Save `town` of `store` one step before its first autosave, then open it
// in a new session, as the playback checks start.
internal suspend fun Checking.openBeforeAutosave(store: TownStore, town: Town): Session {
    town.game.advance((Playback.SAVE_INTERVAL - 1u).toUShort())
    store.save(town)
    val session = session(store)
    session.load(Source.Resume)
    session.settle()
    assertEquals(Playback.SAVE_INTERVAL - 1u, session.status?.tick)
    return session
}

// The straight bridge across the river that the Swift checks tap out with
// the road tool. It costs 240.
internal fun Game.buildBridge(): Boolean {
    val plan = previewStreet(130f, 400f, 370f, 400f, 12f, StreetShape.Straight)
    return plan != null && plan.allowed && plan.cost == 240 && buildStreet(plan.id)
}

// The window of the level after this one, as it opens when it is reached.
internal fun Game.nextLevelUp(): LevelUpWindow = levelUpWindow(progression().mission!!.next)

// What the Swift checks read from their session, which holds every tool.
// Here the street tool holds its own.
private val Session.streetTool: StreetTool? get() = tool as? StreetTool
internal val Session.start: Point? get() = streetTool?.start
internal val Session.preview: StreetPreview? get() = streetTool?.preview
internal val Session.corner: Point? get() = streetTool?.corner
internal fun Session.clearStart() = streetTool!!.clearStart()

// One painted line of a map: its kind, and the box around its points.
internal class Marking(val kind: Int, val bounds: Bounds)

internal val TownMap.paint: List<Marking>
    get() = buildList {
        var i = 0
        while (i < markings.size) {
            val count = markings[i].toInt()
            add(Marking(markings[i + 1].toInt(), FloatArray(count * 2) { markings[i + 3 + it] }.bounds()))
            i += 3 + count * 2
        }
    }
