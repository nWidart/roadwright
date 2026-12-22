package com.playroadwright.game.roads.highways

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.layouts.layoutStroke
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import uniffi.roadwright_native.RoadEdit
import uniffi.roadwright_native.RoadPlan

// Roundabout slips: tap the centre of a four-way roundabout to preview a
// slip lane for each right turn, then Build adds them all. Ported from
// the `.slips` mode of the iOS road tool, which previews and confirms an
// edit as the other lane tools do.
class RoundaboutSlipsTool(private val session: Session) : Tool {
    // What the tap would build, or why it cannot.
    var plan by mutableStateOf<RoadPlan?>(null)
        private set
    // The tap that Build confirms, and its reach.
    private var pending by mutableStateOf<Pair<RoadEdit, Float>?>(null)

    val canBuild: Boolean get() = pending != null

    init {
        session.selectSlipRoad()
    }

    override fun touch(stroke: Stroke, ended: Boolean) {
        val request = session.generation
        val contact = session.gesture
        pending = null
        val edit = RoadEdit.Slips(stroke.point.x.toFloat(), stroke.point.y.toFloat())
        val reach = stroke.reach
        session.enqueue {
            if (!ended && request != session.generation) return@enqueue
            val answer = session.ask { it.changeRoad(edit, reach, false) }
            if (contact != session.gesture || request != session.generation || session.tool !== this) return@enqueue
            plan = answer
            if (ended) {
                if (answer?.allowed == true) pending = edit to reach
                session.cue(if (pending == null) Cue.REFUSED else Cue.CHOOSE)
            }
        }
    }

    fun build() {
        val (edit, reach) = pending ?: return
        if (session.tool !== this) return
        pending = null
        plan = null
        session.enqueue {
            // The town may have changed since the preview. Say why, as iOS
            // does, rather than report a failed edit.
            val check = session.ask { it.changeRoad(edit, reach, false) }
            if (check?.allowed != true) {
                session.notice = check?.note ?: "Choose a road"
                session.cue(Cue.REFUSED)
                return@enqueue
            }
            session.commit(by = this) { it.changeRoad(edit, reach, true)?.allowed == true }
            session.cue(Cue.ROAD_BUILT)
            session.notice = null
        }
    }

    override fun cancelTouch() {
        pending = null
        plan = null
    }

    override val canGoBack: Boolean get() = pending != null

    // Back drops the slips Build would confirm. With none, Back closes
    // the tool, as Close in the bar says.
    override fun back(): Boolean {
        if (!canGoBack) return false
        session.cancelTouch()
        return true
    }

    override val hint: Hint
        get() {
            plan?.let { plan ->
                val text = when {
                    !plan.allowed || plan.roads.isEmpty() -> plan.note
                    plan.cost < 0 -> "${plan.note} · Refund $${-plan.cost}${upkeepNote(plan.upkeep)}"
                    else -> "${plan.note} · $${plan.cost}${upkeepNote(plan.upkeep)}"
                }
                return Hint(text, refused = !plan.allowed)
            }
            session.notice?.let { return Hint(it, refused = true) }
            return Hint("Tap the centre of a four-way roundabout")
        }
}

// Open Roundabout slips, once the town has reached the slip road.
fun Session.roundaboutSlips() {
    if (loading || !rampsOpen || tool is RoundaboutSlipsTool) return
    keepRoadOptions()
    open(RoundaboutSlipsTool(this))
}

// From the junction panel of a ring: preview its slips at once. Ported
// from the iOS `previewSlips`.
fun Session.previewSlips() {
    val junction = tool as? JunctionTool ?: return
    val centre = junction.panel?.ring ?: return
    if (junction.busy) return
    roundaboutSlips()
    if (tool !is RoundaboutSlipsTool) return
    touch(centre.layoutStroke, ended = true)
}
