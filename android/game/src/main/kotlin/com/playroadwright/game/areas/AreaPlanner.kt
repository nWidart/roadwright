package com.playroadwright.game.areas

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MIN_ZOOM
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.bounds
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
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

    // Read the report, after what is queued. The planner opens with it.
    internal fun load() = session.enqueue {
        try {
            refresh(session.readAreas(), null)
        } catch (error: Exception) {
            currentCoroutineContext().ensureActive()
            failure = error.message ?: error.toString()
        }
    }

    private fun refresh(next: AreaReport, select: Long?) {
        report = next
        borders = next.areas.map(::AreaBorder)
        markets = next.plots.filter { it.open }.map { it.pos }
        selected = next.areas.firstOrNull { it.id == select }?.id ?: next.areas.firstOrNull()?.id
        draft = null
    }

    // The size of the planner's map on the screen, in points, for `fit`.
    var width = 0.0
    var height = 0.0

    // Frame every area and road, or only one area.
    fun fit(only: Long? = null) {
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

    // Pick an area and frame it.
    fun show(id: Long) {
        selected = id
        fit(only = id)
    }

    // Where the plan of a second town begins. Hidden while painting.
    val ring: Point? get() = report?.focus.takeIf { draft == null }

    fun showRing() {
        ring?.let { camera = Camera(it.x, it.y, RING_ZOOM) }
    }

    // What went wrong with the last save, in Rust's words, until the
    // player has read it.
    var problem by mutableStateOf<String?>(null)

    // Save the draft, or remove its area and the districts inside it. It
    // runs in the queue, so a turn of the phone does not stop it.
    fun apply(removing: Boolean = false) {
        val draft = draft ?: return
        val current = report ?: return
        if (applying) return
        applying = true
        session.enqueue {
            try {
                val next = session.writeAreas(draft.plan(current, removing))
                refresh(next, if (removing) draft.area.parent else draft.area.id)
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                // Reading the report back can fail after an edit that
                // took. Keep the plan in step with the town. A disk error
                // never comes here: the save runs later in the queue, and
                // the session's own alert shows it, unlike on iOS.
                if (session.map?.snapshot?.revision != current.revision) {
                    runCatching { session.readAreas() }.getOrNull()?.let { refresh(it, draft.area.id) }
                }
                problem = error.message ?: error.toString()
            } finally {
                applying = false
            }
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

// The scale that shows the ring, in points a metre, as on the web.
private const val RING_ZOOM = 1.25

// Open Towns & districts. Nothing opens while a town loads.
fun Session.planAreas(): AreaPlanner = AreaPlanner(this).also {
    open(it)
    if (tool === it) it.load()
}

// Read the plan of the open town, after what is queued.
suspend fun Session.areaReport(): AreaReport = queued { readAreas() }

// Replace the plan of the open town while the planner is open. Rust's
// Undo takes it back. Answers the new report once the town is saved.
suspend fun Session.applyAreas(edit: AreaEdit): AreaReport {
    val report = queued { writeAreas(edit) }
    // The save that follows the edit.
    waitForInput()
    return report
}

// Call these two in the queue.
private suspend fun Session.writeAreas(edit: AreaEdit): AreaReport {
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
        return readAreas()
    } catch (failure: Exception) {
        cue(Cue.REFUSED)
        throw failure
    }
}

private suspend fun Session.readAreas(): AreaReport {
    val revision = map?.snapshot?.revision ?: throw EditError()
    return ask { game ->
        val (report, notes) = game.notedAreas()
        AreaReport.decode(report, notes).also { it.town = game; it.revision = revision }
    } ?: throw EditError()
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
