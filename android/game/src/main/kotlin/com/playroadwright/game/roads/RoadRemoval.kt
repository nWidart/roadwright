package com.playroadwright.game.roads

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.buildings.removeBuilding
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import kotlin.math.hypot
import kotlin.math.roundToInt
import uniffi.roadwright_native.BuildingTarget
import uniffi.roadwright_native.RoadRemoval

// The bulldozer: slide over a building or a road to see what would go,
// lift to select it, then remove it. Ported from the road removal part of
// the iOS session.
class RoadRemovalTool(private val session: Session) : Tool {
    // The building or the piece of road under the finger while it slides.
    var plotPreview by mutableStateOf<BuildingTarget?>(null)
        private set
    var preview by mutableStateOf<RoadRemoval?>(null)
        private set
    // The building or the piece that the finger lifted over, waiting for
    // Remove.
    var selection by mutableStateOf<BuildingTarget?>(null)
        private set
    // The road card of the inspector selects a piece of road too.
    var removal by mutableStateOf<RoadRemoval?>(null)
        internal set
    // Gives back the card that Demolish came from, until the player picks
    // something else.
    private var card: (() -> Unit)? = null

    override fun touch(stroke: Stroke, ended: Boolean) {
        card = null
        removal = null
        selection = null
        val request = session.generation
        val contact = session.gesture
        session.enqueue {
            if (request != session.generation) return@enqueue
            val (x, y) = stroke.point.let { it.x.toFloat() to it.y.toFloat() }
            // A road can be within finger reach even in the middle of a
            // home. The home comes first.
            val (plot, segment) = session.ask { game ->
                val plot = game.buildingTarget(x, y)
                plot to if (plot == null) game.roadRemoval(x, y, stroke.reach) else null
            } ?: (null to null)
            if (contact != session.gesture || session.tool !== this) return@enqueue
            if (ended) {
                if (request != session.generation) return@enqueue
                plotPreview = null
                preview = null
                selection = plot
                removal = segment
                val missed = plot == null && segment == null
                session.cue(if (missed) Cue.REFUSED else Cue.CHOOSE)
                session.notice = if (missed) "Tap a building or road" else null
            } else {
                if (plotPreview?.key != plot?.key) plotPreview = plot
                if (preview?.road != segment?.road) preview = segment
            }
        }
    }

    // Select the building at `at`, as long as it is still `key`. Back then
    // runs `card` after the tool closes.
    internal fun pick(at: Point, key: String, card: () -> Unit) {
        val request = session.generation
        session.enqueue {
            val target = session.ask { it.buildingTarget(at.x.toFloat(), at.y.toFloat()) }
            if (request != session.generation || session.tool !== this) return@enqueue
            if (target?.key != key) {
                session.notice = "Building changed. Select it again."
                return@enqueue
            }
            this.card = card
            selection = target
        }
    }

    override fun cancelTouch() {
        card = null
        plotPreview = null
        preview = null
        selection = null
        removal = null
    }

    override val canGoBack: Boolean get() = selection != null || removal != null

    // Back gives the card back that Demolish came from, or clears the
    // selection.
    override fun back(): Boolean {
        card?.let { back ->
            session.stopDrawing()
            back()
            return true
        }
        if (selection == null && removal == null && plotPreview == null && preview == null) return false
        session.cancelTouch()
        return true
    }

    // Remove the selected building. It is free.
    fun removeSelected() {
        val selected = selection ?: return
        card = null
        selection = null
        session.enqueue { session.removeBuilding(selected) }
    }

    // Remove the selected piece of road. Undo brings it back.
    fun removeSelectedRoad() {
        val selected = removal ?: return
        removal = null
        session.enqueue {
            session.commit(by = this) { it.removeRoad(selected.road, selected.revision) }
            session.cue(Cue.DEMOLISH)
            session.notice = null
        }
    }

    // Undo and Redo may bring back or take away what was picked.
    override fun replayed(redo: Boolean, note: Any?) {
        selection = null
        removal = null
    }

    override val hint: Hint
        get() {
            (selection ?: plotPreview)?.let { return Hint(session.deck.removalHint(it)) }
            (removal ?: preview)?.let { return Hint(it.summary) }
            return Hint(session.notice ?: "Tap or slide to select a building or road")
        }
}

val RoadRemoval.summary: String
    get() {
        var length = 0.0
        for (i in 2 until line.size step 2) {
            length += hypot((line[i] - line[i - 2]).toDouble(), (line[i + 1] - line[i - 1]).toDouble())
        }
        val back = if (refund == 0) "No refund" else "${dollars(refund, signed = false)} refund"
        val price = back + upkeepNote(upkeep)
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
