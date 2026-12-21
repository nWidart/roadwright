package com.playroadwright.game.roads.advanced

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import uniffi.roadwright_native.RoadChoice

// What the traffic brush has picked: the path it swept and the vehicles
// within 18 m of it, as x and y pairs. Ported from the iOS `TrafficBrush`.
data class TrafficBrush(
    val path: List<Float> = emptyList(),
    val vehicles: List<Float> = emptyList(),
    val released: Boolean = false,
) {
    val canClear: Boolean get() = released && vehicles.isNotEmpty()

    val hint: String
        get() {
            if (path.isEmpty()) return "Brush over vehicles to select them"
            val count = vehicles.size / 2
            val label = if (count == 1) "1 vehicle" else "$count vehicles"
            return if (canClear) "$label · Clearing cannot be undone" else label
        }
}

// Clear traffic: brush over vehicles, then take them off the map. Their
// trips end. Roads, buildings and the edit history stay as they are, and
// Undo cannot bring the vehicles back. Ported from the iOS session.
class TrafficTool(private val session: Session, override val road: RoadChoice) : RoadModeTool {
    override val mode: RoadEditMode get() = RoadEditMode.CLEAR_TRAFFIC

    var brush by mutableStateOf(TrafficBrush())
        private set

    override fun touch(stroke: Stroke, ended: Boolean) {
        if (brush.released) brush = TrafficBrush()
        val request = session.generation
        val contact = session.gesture
        session.enqueue {
            if (!ended && request != session.generation) return@enqueue
            val path = stroke.roadPath
            val hits = session.ask { it.trafficBrush(path, false) }.orEmpty()
            if (contact != session.gesture || (ended && request != session.generation)) return@enqueue
            brush = TrafficBrush(path, hits, ended)
            if (ended) {
                session.cue(if (hits.isEmpty()) Cue.REFUSED else Cue.CHOOSE)
                if (hits.isEmpty()) session.notice = "No vehicles here"
            }
        }
    }

    // Take the selected vehicles off the map. This cannot be undone.
    fun clear() {
        if (!brush.canClear) return
        val path = brush.path
        brush = TrafficBrush()
        session.enqueue {
            if (session.ask { it.trafficBrush(path, false) }.isNullOrEmpty()) return@enqueue
            // The brush clears trips. It takes no place in the Undo history.
            session.change { it.trafficBrush(path, true).isNotEmpty() }
            session.cue(Cue.DEMOLISH)
        }
    }

    override fun cancelTouch() {
        if (brush.path.isNotEmpty()) brush = TrafficBrush()
    }

    override val canGoBack: Boolean get() = brush.canClear

    override fun back(): Boolean {
        if (!canGoBack) return false
        session.cancelTouch()
        return true
    }

    override val hint: Hint
        get() = session.notice?.let { Hint(it, true) } ?: Hint(brush.hint)
}
