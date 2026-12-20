package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

// Towns & districts: plan the borders of towns and districts and compare
// them. It opens from the menu as a full screen over the map, and keeps
// the town still while it is open. One finger never reaches the play map,
// so it draws nothing there. Its own map has its own camera, so the play
// view stays as it was. Ported from the iOS AreaPlanner and AreaScreen.
class AreaPlanner internal constructor(private val session: Session) : Tool {
    // Null until the report is read, as the iOS screen shows "Opening".
    var report by mutableStateOf<AreaReport?>(null)
        private set
    // Why the report could not be read.
    var failure by mutableStateOf<String?>(null)
        private set
    // Null fits the town's tiles.
    var camera by mutableStateOf<Camera?>(null)
    var selected by mutableStateOf<Long?>(null)
    var draft by mutableStateOf<AreaDraft?>(null)
    // Saving a plan. Everything waits until it is over.
    var applying by mutableStateOf(false)
        private set
    var borders by mutableStateOf(emptyList<AreaBorder>())
        private set
    // Shops with an open speciality market.
    var markets by mutableStateOf(emptyList<Point>())
        private set

    val selection: MapArea? get() = report?.areas?.firstOrNull { it.id == selected }

    // Read the report once, when the screen first shows.
    suspend fun load() {
        if (report != null || failure != null) return
        try {
            refresh(session.areaReport(), null)
        } catch (error: Exception) {
            currentCoroutineContext().ensureActive()
            failure = error.message ?: error.toString()
        }
    }

    fun refresh(next: AreaReport, select: Long?) {
        report = next
        borders = next.areas.map(::AreaBorder)
        markets = next.plots.filter { it.open }.map { it.pos }
        selected = next.areas.firstOrNull { it.id == select }?.id ?: next.areas.firstOrNull()?.id
        draft = null
    }

    // Frame every area and road, or one area, on a map of this size in
    // points.
    fun fit(width: Double, height: Double, only: Long? = null) {
        var frame: Bounds? = null
        for (border in borders) if (only == null || border.pin.id == only) frame = border.bounds.union(frame)
        if (only == null) {
            for (road in session.map?.roads.orEmpty()) frame = road.line.bounds().union(frame)
            draft?.let { frame = AreaBorder(it.area).bounds.union(frame) }
        }
        val rect = frame
        if (rect == null) {
            camera = null
            return
        }
        val zoom = minOf(width / (rect.width + 140), height / (rect.height + 140))
        camera = Camera(rect.midX, rect.midY, zoom.coerceIn(MIN_ZOOM, 2.0))
    }

    // Save the draft, or remove its area and the districts inside it.
    // Answers what went wrong, in Rust's words.
    suspend fun apply(removing: Boolean = false): String? {
        val draft = draft ?: return null
        val current = report ?: return null
        applying = true
        try {
            val next = session.applyAreas(draft.plan(current, removing))
            refresh(next, if (removing) draft.area.parent else draft.area.id)
            return null
        } catch (error: Exception) {
            currentCoroutineContext().ensureActive()
            // A disk error can follow an edit that took. Keep the plan and
            // Undo in step with the town.
            if (session.map?.snapshot?.revision != current.revision) {
                runCatching { session.areaReport() }.getOrNull()?.let { refresh(it, draft.area.id) }
            }
            return error.message ?: error.toString()
        } finally {
            applying = false
        }
    }

    override fun touch(stroke: Stroke, ended: Boolean) {}

    override fun cancelTouch() {
        draft?.finish(cancelled = true)
    }

    // Back drops the draft, as Cancel does, then leaves, as Done does.
    override fun back(): Boolean {
        if (applying) return true
        if (draft == null) return false
        draft = null
        return true
    }

    override val canGoBack: Boolean get() = draft != null
    override val hint: Hint? get() = null
    override val draws: Boolean get() = false
    override val stopsClock: Boolean get() = true
    override val busy: Boolean get() = applying
}

// Open Towns & districts.
fun Session.planAreas(): AreaPlanner = AreaPlanner(this).also(::open)

// Read the plan of the open town, after what is queued.
suspend fun Session.areaReport(): AreaReport = queued { readAreas() }

// Replace the plan of the open town while the planner is open. Rust's
// Undo takes it back. Answers the new report once the town is saved.
suspend fun Session.applyAreas(edit: AreaEdit): AreaReport {
    val report = queued {
        try {
            val planner = tool as? AreaPlanner
            if (loading || planner == null) throw EditError()
            val text = AreaReport.encode(edit.areas)
            commit(by = planner) { game ->
                val revision = edit.report.revision
                if (game !== edit.report.town || revision == null) throw EditError()
                val reason = game.setAreas(text, revision)
                if (reason.isNotEmpty()) throw AreaError(reason)
                true
            }
            cue(Cue.PLACE)
            readAreas()
        } catch (failure: Exception) {
            cue(Cue.REFUSED)
            throw failure
        }
    }
    // The save that follows the edit.
    waitForInput()
    return report
}

private suspend fun Session.readAreas(): AreaReport {
    val revision = map?.snapshot?.revision ?: throw EditError()
    return ask { game -> AreaReport.decode(game.areaReport()).also { it.town = game; it.revision = revision } }
        ?: throw EditError()
}

// Run in the queue and answer, or fail when the session closed first.
private suspend fun <T> Session.queued(action: suspend () -> T): T {
    val result = CompletableDeferred<T>()
    enqueue {
        try {
            result.complete(action())
        } catch (failure: Exception) {
            currentCoroutineContext().ensureActive()
            result.completeExceptionally(failure)
        }
    }.invokeOnCompletion { result.completeExceptionally(EditError()) }
    return result.await()
}
