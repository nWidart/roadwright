package com.playroadwright.game.study

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.TimeMark
import kotlin.time.TimeSource
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.LostTimeRing
import uniffi.roadwright_native.RoadNote
import uniffi.roadwright_native.RoadNotes
import uniffi.roadwright_native.Status

// Where drivers lose the most time, and what they think of new roads. The
// map shows both with every layer and with none. Read once for each second
// of the town. Use it from the session's thread.
class RoadMarks(private val session: Session, private val clock: TimeSource = TimeSource.Monotonic) : Session.Watcher {
    private data class Read(val rings: List<LostTimeRing>, val notes: RoadNotes?)

    private var read by mutableStateOf(NONE)
    // The worst junctions, the worst one first.
    val rings: List<LostTimeRing> get() = read.rings

    // The second of the town that `read` is of, and when it was read.
    private var second: ULong? = null
    private var at: TimeMark? = null
    private var asked = false
    private var next: Read? = null

    init {
        session.watch(this)
    }

    // The labels that show at this zoom, the oldest first.
    fun notes(zoom: Double): List<RoadNote> = read.notes?.takeIf {
        zoom >= it.leastZoom && !(it.hideWhileBuilding && session.drawing)
    }?.notes.orEmpty()

    // How many labels may show at this zoom. Null for as many as fit.
    fun most(zoom: Double): Int? = if (zoom < FAR_OUT) read.notes?.mostFarOut?.toInt() else null

    // At the highest speed a second of the town is an eighth of a second,
    // so a town that plays may show one that is a little older.
    override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
        val now = status.tick / 10u
        val edited = previous == null || map !== session.map
        val rested = !session.playing || at.let { it == null || it.elapsedNow() > REST }
        if (map != null && (edited || now != second && rested)) next = session.ask { read(it, now) }
    }

    override fun shown(previous: Status?, status: Status) {
        next?.let { read = it }
        next = null
    }

    // Catch up once the clock stands still. The map calls this whenever it
    // looks again at what the session shows.
    fun look() {
        val now = (session.status ?: return).tick / 10u
        if (session.playing || session.loading || asked || now == second) return
        asked = true
        session.enqueueAside {
            asked = false
            val tick = session.status?.tick ?: return@enqueueAside
            session.ask { read(it, tick / 10u) }?.let { read = it }
        }
    }

    private fun read(game: Game, now: ULong): Read {
        second = now
        at = clock.markNow()
        return Read(game.lostTimeRings(), game.roadNotes())
    }

    private companion object {
        val NONE = Read(emptyList(), null)
        val REST = 400.milliseconds
        // Points a metre below which the whole town is in sight.
        const val FAR_OUT = 0.5
    }
}
