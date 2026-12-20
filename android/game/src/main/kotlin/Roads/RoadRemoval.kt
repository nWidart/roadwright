package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.math.hypot
import kotlin.math.roundToInt
import uniffi.roadwright_native.RoadRemoval

// The bulldozer: slide over a road to see which piece would go, lift to
// select it, then remove it. Ported from the road removal part of the
// iOS session. It removes roads only. On iOS the same tool also selects
// buildings, which the buildings track brings.
class RoadRemovalTool(private val session: Session) : Tool {
    // The piece under the finger while it slides.
    var preview by mutableStateOf<RoadRemoval?>(null)
        private set
    // The piece that the finger lifted over, waiting for Remove.
    var removal by mutableStateOf<RoadRemoval?>(null)
        private set

    override fun touch(stroke: Stroke, ended: Boolean) {
        removal = null
        val request = session.generation
        val contact = session.gesture
        session.enqueue {
            if (request != session.generation) return@enqueue
            val (x, y) = stroke.point.let { it.x.toFloat() to it.y.toFloat() }
            // A road can be within finger reach even in the middle of a
            // home. A building under the finger is not a road.
            val segment = session.ask { if (it.buildingTarget(x, y) != null) null else it.roadRemoval(x, y, stroke.reach) }
            if (contact != session.gesture || session.tool !== this) return@enqueue
            if (ended) {
                if (request != session.generation) return@enqueue
                preview = null
                removal = segment
                session.cue(if (segment == null) Cue.REFUSED else Cue.CHOOSE)
                session.notice = if (segment == null) "Tap a road" else null
            } else if (preview?.road != segment?.road) {
                preview = segment
            }
        }
    }

    override fun cancelTouch() {
        preview = null
        removal = null
    }

    override val canGoBack: Boolean get() = removal != null

    // Back clears the selection.
    override fun back(): Boolean {
        if (removal == null && preview == null) return false
        session.cancelTouch()
        return true
    }

    // Remove the selected piece. Undo brings it back.
    fun remove() {
        val selected = removal ?: return
        removal = null
        session.enqueue {
            session.commit(by = this) { it.removeRoad(selected.road, selected.revision) }
            session.cue(Cue.DEMOLISH)
            session.notice = null
        }
    }

    override val hint: Hint
        get() = Hint((removal ?: preview)?.summary ?: session.notice ?: "Tap or slide to select a road")
}

val RoadRemoval.summary: String
    get() {
        var length = 0.0
        for (i in 2 until line.size step 2) {
            length += hypot((line[i] - line[i - 2]).toDouble(), (line[i + 1] - line[i - 1]).toDouble())
        }
        val price = if (refund == 0) "No refund" else "${dollars(refund, signed = false)} refund"
        val question = if (auxiliaryLane) "Remove ramp and auxiliary lane? · $price"
        else "Remove ${length.roundToInt()} m of road? · $price"
        if (lostAccess == 0u) return question
        val plots = if (lostAccess == 1u) "1 building" else "$lostAccess buildings"
        return "$question\n$plots will lose road access"
    }

// Open the bulldozer.
fun Session.removeRoads() {
    if (loading || status == null) return
    if (tool is RoadRemovalTool) return
    keepRoadOptions()
    open(RoadRemovalTool(this))
}
