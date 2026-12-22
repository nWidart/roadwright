package com.playroadwright.game.junctions

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.revealing
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.JunctionView
import uniffi.roadwright_native.LightsNow
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.Status

// The highest the junction panel gets, in points.
const val PANEL_HEIGHT = 640.0
private const val ROOM_ABOVE = 150.0
private const val ROOM_BESIDE = 100.0
private const val EDGE = 40.0

data class JunctionSight(val node: UInt, val sheet: Bounds)

// Move just enough to show the junction `at` clear of its panel. A turn of
// the phone can also leave it off the screen. The sheet of `sight` is in
// points of the map view here.
fun Camera.showing(sight: JunctionSight, at: Point, center: Point): Camera {
    val clear = revealing(at, sight.sheet, center)
    val x = center.x + (at.x - clear.x) * zoom
    val y = center.y + (at.y - clear.y) * zoom
    return clear.copy(
        x = clear.x + (x - x.coerceIn(EDGE, 2 * center.x - EDGE)) / zoom,
        y = clear.y + (y - y.coerceIn(EDGE, 2 * center.y - EDGE)) / zoom)
}

// The junction tool: the clock stops and a yellow ring marks every
// junction. Tap a ring, or slide to it with the magnifier, to open the
// junction panel. Behind the panel the town goes on if it ran before, so
// its lights can be watched and measured. Ported from the junction parts of the iOS session and
// its JunctionSelection.
class JunctionTool(private val session: Session) : Tool {
    // The ring under the sliding finger.
    var hover by mutableStateOf<UInt?>(null)
        private set
    // The junction the panel shows. Null while the player picks one.
    var panel by mutableStateOf<JunctionView?>(null)
        private set
    // Where the sheet of that panel lies in the window, in points.
    var sheet by mutableStateOf<Bounds?>(null)
    // What the lights do now, while the player looks at them.
    var lights by mutableStateOf<LightsNow?>(null)
        private set
    // The junction whose lights the player has open.
    private var watched: UInt? = null
    // The panel opens on its lanes, for a queue that names one.
    var showsLanes = false
        private set
    // Why the last lane link was refused, under the Lanes tab.
    var message by mutableStateOf<String?>(null)

    // An edit is on its way, so the panel takes no other until it is done.
    override var busy by mutableStateOf(false)
        private set

    override fun touch(stroke: Stroke, ended: Boolean) {
        val request = session.generation
        session.enqueue {
            if (session.tool !== this || request != session.generation) return@enqueue
            val points = session.map?.snapshot?.junctions ?: return@enqueue
            val node = nearestJunction(stroke, points)
            if (!ended) {
                hover = node
            } else if (node != null) {
                val view = session.ask { it.junction(node) }
                if (session.tool === this && request == session.generation) {
                    select(view)
                    session.cue(if (view == null) Cue.REFUSED else Cue.CHOOSE)
                }
            } else {
                hover = null
                session.cue(Cue.REFUSED)
                session.notice = "Tap a highlighted junction"
            }
        }
    }

    // Show this junction in the panel, or none.
    internal fun select(view: JunctionView?, lanes: Boolean = false) {
        hover = null
        message = null
        showsLanes = lanes
        if (view?.node != panel?.node) leaveLights()
        put(view)
    }

    // The picked junction and the box to keep it clear of, in points of the
    // window. The panel leaves room above it on a screen that stands up, and
    // beside it on a wide one. Null when it leaves neither.
    val sight: JunctionSight?
        get() {
            val node = panel?.node ?: return null
            val sheet = sheet ?: return null
            // The tabs differ in height. Make room for the highest at once, so
            // the map moves once and not at each tab.
            val top = minOf(sheet.minY, sheet.maxY - PANEL_HEIGHT)
            return when {
                top >= ROOM_ABOVE -> JunctionSight(node, sheet.copy(minY = top))
                sheet.minY >= ROOM_ABOVE -> JunctionSight(node, sheet)
                // No way out over the top, so the junction goes to the side.
                sheet.minX > ROOM_BESIDE -> JunctionSight(node, sheet.copy(minY = -10_000.0))
                else -> null
            }
        }

    // The clock stops while the player picks a junction.
    private fun put(view: JunctionView?) {
        val changed = (panel == null) != (view == null)
        panel = view
        if (changed) session.toolChanged()
    }

    override val stopsClock: Boolean get() = panel == null
    override val replayStopsClock: Boolean get() = panel == null

    // The player opened the lights of this junction. What was measured
    // before the last change is forgotten, as on the web. A screen made
    // again shows lights that are open already, and forgets nothing.
    fun watchLights() {
        val node = panel?.node ?: return
        if (watched == node) return
        watched = node
        session.enqueue { readLights(node, opening = true) }
    }

    fun leaveLights() {
        watched = null
        lights = null
    }

    private suspend fun readLights(node: UInt, opening: Boolean = false) {
        if (watched != node) return
        val now = session.ask { if (opening) it.openLights(node) else it.lightsNow(node) }
        if (watched == node) lights = now
    }

    // The queues and the lights change as the town goes on behind the
    // panel. Twice a second of the town is often enough.
    override suspend fun stepping(from: Status, to: Status) {
        val node = panel?.node ?: return
        if (busy || from.tick / 5u == to.tick / 5u) return
        val now = session.ask { it.junction(node) } ?: return
        if (panel?.node != node) return
        put(now)
        readLights(node)
    }

    // The panel closed. The tool stays open to choose another junction.
    fun deselect() = select(null)

    override fun cancelTouch() {
        hover = null
    }

    // With the panel open, Back closes it first, as it closes any sheet.
    // On the map there is nothing to take back, so Back closes the tool.
    override fun back(): Boolean = false

    override val canGoBack: Boolean get() = false

    override val hint: Hint
        get() = Hint(
            if (session.map?.snapshot?.junctions?.isEmpty() == true) "Join three roads to make a junction"
            else session.notice ?: "Tap a ring to edit the junction")

    // Change the junction the panel shows. Rust refuses an edit made on a
    // town that changed since the panel read it, and one that breaks a
    // rule, such as taking the last way out of a road. Answers whether
    // the edit was sent: none is while another edit, Undo or Redo runs.
    fun change(edit: JunctionEdit): Boolean {
        val current = panel ?: return false
        if (busy || session.tool !== this) return false
        busy = true
        session.enqueue {
            try {
                // Read the junction back in the same trip as the edit.
                var updated: JunctionView? = null
                try {
                    session.commit(by = this) { game ->
                        game.changeJunction(current.node, current.revision, edit)
                            .also { if (it) updated = game.junction(current.node) }
                    }
                } catch (_: EditError) {
                    // The session reports a refused edit as a changed town.
                    // Here it is the player's to fix, so say why instead.
                    session.cue(Cue.REFUSED)
                    refused(edit, current)
                    return@enqueue
                }
                session.cue(Cue.SIGN)
                show(current.node, updated)
                readLights(current.node)
            } finally {
                busy = false
            }
        }
        return true
    }

    private fun refused(edit: JunctionEdit, junction: JunctionView) {
        if (edit !is JunctionEdit.Link) return
        message = if (junction.motorway) "Keep motorway lanes straight and clear of crossing traffic."
        else "Keep at least one way out of each road."
    }

    // Undo and Redo change the junction under the panel, or take it away.
    // Hold the panel and read the junction again straight after them, as
    // iOS does, so no edit is sent to the junction as it was.
    override fun replaying(redo: Boolean) {
        val node = panel?.node ?: return
        busy = true
        session.enqueue {
            try {
                refresh(node)
            } finally {
                busy = false
            }
        }
    }

    private suspend fun refresh(node: UInt) {
        show(node, session.ask { it.junction(node) })
        readLights(node)
    }

    private fun show(node: UInt, updated: JunctionView?) {
        if (panel?.node == node) {
            put(updated)
            message = null
        }
    }
}

// Open the junction tool, with this junction's panel open, or none. The
// play bar's Junctions button and the road catalogue's Edit junctions
// call it. A queue names a junction and opens its panel on the `lanes`.
fun Session.junctions(panel: JunctionView? = null, lanes: Boolean = false) {
    if (loading || status == null) return
    keepRoadOptions()
    val tool = tool as? JunctionTool ?: JunctionTool(this).also(::open)
    tool.select(panel, lanes)
}

// Centre the map on the queue of the town overview and open its lanes.
// Answers false when the junction or the map changed since the overview
// read them.
suspend fun Progress.reviewJunction(report: QueueAdvice, survey: MapPaths): Boolean {
    val panel = read { it.junction(report.node) } ?: return false
    if (!guide(NextStep.Locate(report.x, report.y), survey)) return false
    session.junctions(panel, lanes = true)
    return true
}
