package com.playroadwright.game.roads.advanced

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.RoadChoice

// Build a road beside a ground road, `spacing` metres from centre to
// centre. It uses a road card but confirms the whole route like a layout:
// tap beside the road, check the preview, then Build. Ported from the
// parallel part of the iOS layout tool.
class ParallelTool(private val session: Session, override val road: RoadChoice, val spacing: Int) : RoadModeTool {
    override val mode: RoadEditMode get() = RoadEditMode.PARALLEL

    var preview by mutableStateOf<LayoutPreview?>(null)
        private set
    // The finger lifted over the preview, so Build may place it.
    var released by mutableStateOf(false)
        private set
    val canBuild: Boolean get() = released && preview?.allowed == true

    init {
        session.selectEditedRoad(road)
    }

    override fun touch(stroke: Stroke, ended: Boolean) {
        val request = session.generation
        val contact = session.gesture
        if (released) released = false
        session.enqueue {
            if (request != session.generation) return@enqueue
            val point = stroke.point
            val draft = session.ask { it.previewParallel(point.x.toFloat(), point.y.toFloat(), spacing.toFloat()) }
            if (contact != session.gesture || (ended && request != session.generation)) return@enqueue
            preview = draft
            released = ended
            if (ended) session.cue(if (canBuild) Cue.CHOOSE else Cue.REFUSED)
        }
    }

    // Place the previewed road. One Undo takes it out.
    fun build() {
        val draft = preview?.takeIf { canBuild } ?: return
        preview = null
        released = false
        session.enqueue {
            session.commit(by = this) { it.buildLayout(draft.id) }
            session.cue(Cue.ROAD_BUILT)
            session.notice = null
        }
    }

    override fun cancelTouch() {
        preview = null
        released = false
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    override val canGoBack: Boolean get() = preview != null

    // Back drops the preview.
    override fun back(): Boolean {
        if (preview == null) return false
        session.cancelTouch()
        return true
    }

    override val hint: Hint
        get() {
            val draft = preview ?: return Hint(session.notice ?: "Tap beside a ground road · Slide to switch sides")
            if (!draft.allowed) return Hint(draft.note, true)
            return Hint("${draft.note} · ${dollars(draft.cost, signed = false)}${upkeepNote(draft.upkeep)}")
        }
}
