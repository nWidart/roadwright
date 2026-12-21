package com.playroadwright.game.roads.advanced

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.RoadEdit
import uniffi.roadwright_native.RoadPin as RoadAnchor
import uniffi.roadwright_native.RoadPlan

// Change roads that are already there: upgrade, reshape, lay out a grid,
// paint bus lanes, add or remove a lane and cut roads with a brush. Rust
// plans each edit with the web editor's rules and prices. Ported from the
// road edit part of the iOS session.
class RoadEditTool(
    private val session: Session,
    override val road: RoadChoice,
    override val mode: RoadEditMode,
    // The width of a grid block, in metres.
    val block: Int,
) : RoadModeTool {
    // The kerb or junction a first tap chose. The next tap reshapes or
    // widens from it.
    var pin by mutableStateOf<RoadAnchor?>(null)
        internal set
    // The edit under the finger, or the one waiting for the player.
    var plan by mutableStateOf<RoadPlan?>(null)
        internal set
    // A previewed edit the bar's button confirms, with its reach.
    var pending by mutableStateOf<PendingRoadEdit?>(null)
        internal set
    var grid by mutableStateOf(RoadGrid())
        private set

    init {
        session.selectEditedRoad(road)
    }

    // A refused plan or a notice shows in red.
    val refused: Boolean get() = plan?.allowed == false || session.notice != null

    // Drop stale motion, never a release. Read the pin inside the queue so
    // that a quick second tap uses the pin the first one chose.
    override fun touch(stroke: Stroke, ended: Boolean) {
        // An upgrade from the inspector waits for Apply.
        if (mode == RoadEditMode.UPGRADE && pending != null) return
        val request = session.generation
        val contact = session.gesture
        if (pending != null) pending = null
        session.enqueue {
            if (!ended && request != session.generation) return@enqueue
            val point = stroke.point
            val edit = if (mode == RoadEditMode.GRID) {
                grid.edit(point, block) ?: run {
                    val (next, valid) = grid.point(point, ended)
                    grid = next
                    if (ended) {
                        session.cue(if (valid) Cue.ROAD_START else Cue.REFUSED)
                        session.notice = if (valid) null else "Make the first side at least 12 m long"
                    }
                    return@enqueue
                }
            } else {
                stroke.roadEdit(mode, pin)
            }
            val reach = pin?.reach ?: stroke.reach
            val draft = session.ask { it.changeRoad(edit, reach, false) }
            // An allowed edit that changes no road chose a kerb or a junction.
            val anchor = draft?.takeIf { it.allowed && it.roads.isEmpty() }?.anchor
            if (mode.confirms) {
                if (contact != session.gesture || request != session.generation) return@enqueue
                if (mode.widening && ended && anchor != null) {
                    pin = anchor
                    plan = null
                    session.cue(Cue.CHOOSE)
                    return@enqueue
                }
                plan = draft
                if (ended) {
                    if (draft?.allowed == true) pending = PendingRoadEdit(edit, reach)
                    session.cue(if (pending == null) Cue.REFUSED else Cue.CHOOSE)
                }
                return@enqueue
            }
            if (!ended) {
                if (contact == session.gesture) plan = draft
                return@enqueue
            }
            plan = null
            if (anchor != null) {
                pin = anchor
                session.cue(Cue.CHOOSE)
            } else if (draft?.allowed == true) {
                commit(edit, reach)
                pin = null
                if (mode == RoadEditMode.GRID) grid = RoadGrid()
                session.cue(if (mode == RoadEditMode.GRID) Cue.ROAD_BUILT else Cue.UPGRADE)
                session.notice = null
            } else if (request == session.generation) {
                session.cue(Cue.REFUSED)
                session.notice = draft?.note ?: "Choose a road"
            }
        }
    }

    // Build, Apply, Remove or Cut the previewed edit.
    fun confirm() {
        val (edit, reach) = pending ?: return
        pin = null
        pending = null
        plan = null
        val cutting = mode.cutting || mode == RoadEditMode.REMOVE_LANE
        session.enqueue {
            val draft = session.ask { it.changeRoad(edit, reach, false) }
            if (draft?.allowed != true) {
                session.notice = draft?.note ?: "Choose a road"
                session.cue(Cue.REFUSED)
                return@enqueue
            }
            commit(edit, reach)
            session.cue(if (cutting) Cue.DEMOLISH else Cue.ROAD_BUILT)
            session.notice = null
        }
    }

    // Nothing changes between the check and the edit: both run in one
    // queued action.
    private suspend fun commit(edit: RoadEdit, reach: Float) {
        session.commit(by = this) { it.changeRoad(edit, reach, true)?.allowed == true }
    }

    override fun cancelTouch() {
        if (pending != null) pending = null
        plan = null
        if (grid.hover != null) grid = grid.copy(hover = null)
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    // A pin, a grid corner or an edit waiting for the bar's button.
    override val canGoBack: Boolean get() = pin != null || grid.origin != null || pending != null

    // Back drops the second corner of a grid, then everything else.
    override fun back(): Boolean {
        if (!canGoBack) return false
        if (mode == RoadEditMode.GRID && grid.axis != null) {
            session.cancelTouch()
            session.enqueue { grid = grid.copy(axis = null) }
        } else {
            clearStart()
        }
        return true
    }

    fun clearStart() {
        session.cancelTouch()
        session.enqueue {
            pin = null
            grid = RoadGrid()
            session.notice = null
        }
    }

    // Undo and Redo leave nothing pinned.
    override fun replayed(redo: Boolean, note: Any?) {
        pin = null
        grid = RoadGrid()
    }

    override val hint: Hint
        get() = Hint(hintText, refused)

    private val hintText: String
        get() {
            plan?.let { return it.editSummary }
            session.notice?.let { return it }
            val pin = pin
            return when {
                mode == RoadEditMode.GRID -> grid.hint
                mode.cutting -> "Brush over roads, then tap Cut"
                mode == RoadEditMode.REMOVE_LANE -> "Tap a highway or street edge to preview one lane"
                mode == RoadEditMode.PAINT -> "Tap or trace a kerb to reserve or reopen a lane"
                mode.widening ->
                    if (pin == null) "Tap a kerb or drag along it" else "Tap the end to preview · Check the highlighted side"
                pin != null -> if (pin.junction) "Tap a new junction position" else "Tap where the road should bend"
                mode == RoadEditMode.RESHAPE -> "Drag a road to bend it or a junction to move it"
                road.backward.toInt() == 0 -> "Drag with traffic · Tap a matching road to reverse"
                else -> "Tap a road or drag along several to upgrade"
            }
        }
}

// A previewed edit that waits for the player to confirm it, with the
// reach of the stroke that chose it.
data class PendingRoadEdit(val edit: RoadEdit, val reach: Float)
