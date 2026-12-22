package com.playroadwright.game.junctions

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.JunctionView
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice

// The junction tool: the clock stops and a yellow ring marks every
// junction. Tap a ring, or slide to it with the magnifier, to open the
// junction panel. Ported from the junction parts of the iOS session and
// its JunctionSelection.
class JunctionTool(private val session: Session) : Tool {
    // The ring under the sliding finger.
    var hover by mutableStateOf<UInt?>(null)
        private set
    // The junction the panel shows. Null while the player picks one.
    var panel by mutableStateOf<JunctionView?>(null)
        private set
    // The panel opens on its lanes, for a queue that names one.
    var showsLanes = false
        internal set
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
    internal fun select(view: JunctionView?) {
        hover = null
        message = null
        showsLanes = false
        panel = view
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

    private suspend fun refresh(node: UInt) = show(node, session.ask { it.junction(node) })

    private fun show(node: UInt, updated: JunctionView?) {
        if (panel?.node == node) {
            panel = updated
            message = null
        }
    }
}

// Open the junction tool, with this junction's panel open, or none. The
// play bar's Junctions button and the road catalogue's Edit junctions
// call it.
fun Session.junctions(panel: JunctionView? = null) {
    if (loading || status == null) return
    keepRoadOptions()
    val tool = tool as? JunctionTool ?: JunctionTool(this).also(::open)
    tool.select(panel)
}

// Open the lanes of a junction that a queue names.
internal fun Session.junctionLanes(panel: JunctionView) {
    junctions(panel)
    (tool as? JunctionTool)?.showsLanes = true
}

// Centre the map on the queue of the town overview and open its lanes.
// Answers false when the junction or the map changed since the overview
// read them.
suspend fun Progress.reviewJunction(report: QueueAdvice, survey: MapPaths): Boolean {
    val panel = read { it.junction(report.node) } ?: return false
    if (!guide(NextStep.Locate(report.x, report.y), survey)) return false
    session.junctionLanes(panel)
    return true
}
