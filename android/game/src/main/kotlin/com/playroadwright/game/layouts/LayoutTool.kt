package com.playroadwright.game.layouts

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.price
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.plans.words
import com.playroadwright.game.roads.advanced.ParallelTool
import com.playroadwright.game.roads.advanced.ROAD_TOOLS_TAB
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import java.util.WeakHashMap
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.floor
import kotlin.math.sign
import uniffi.roadwright_native.JunctionPoint
import uniffi.roadwright_native.LayoutChoice
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.layoutCatalogue

// The group of the road catalogue that shows the layouts, after Tools,
// as on iOS.
const val ROAD_LAYOUTS_TAB = ROAD_TOOLS_TAB + 1

// An interchange is drawn in its catalogue card from its own roads.
val LayoutChoice.interchange: Boolean get() = illustration.isNotEmpty()

// 0 for the roundabouts, 1 for the interchanges and 2 for the turn lanes.
val LayoutChoice.group: Int get() = if (turn != null) 2 else if (interchange) 1 else 0

val LayoutChoice.hint: String
    get() {
        turn?.let {
            return if (it == 0u) "Tap a junction or the middle of a road"
            else "Tap a junction or tap on the road, just off centre on the side you want"
        }
        return if (interchange) "Dry land or straight highway · Drag to rotate in 1° steps · Two fingers to pan"
        else "Tap a road, junction or open ground"
    }

// Where a layout goes and which way it faces, in steps of 1°. A drag
// picks a new heading for an interchange. A tap only moves the centre.
class LayoutSite(choice: LayoutChoice, stroke: Stroke, degrees: Int = 0) {
    val point: Point
    val degrees: Int
    val zoom: Double = stroke.zoom
    val reach: Float = stroke.reach

    init {
        if (choice.interchange && stroke.dragged) {
            point = stroke.origin
            val direction = atan2(stroke.point.y - point.y, stroke.point.x - point.x)
            // Round halves away from zero, as Swift does.
            val steps = direction * 180 / PI
            this.degrees = ((sign(steps) * floor(abs(steps) + 0.5)).toInt() + 360) % 360
        } else {
            point = stroke.point
            this.degrees = if (choice.interchange) degrees else 0
        }
    }
}

// Place a ready-made layout: a roundabout, an interchange or turn lanes.
// Tap or slide to preview it, then Build places the whole layout, which
// one Undo takes back. An interchange turns as the finger drags from its
// centre, or with `rotate`. Ported from the layout parts of the iOS
// session.
class LayoutTool(private val session: Session, val choice: LayoutChoice) : Tool {
    var preview by mutableStateOf<LayoutPreview?>(null)
        private set
    // The finger lifted over the preview, so Build may place it.
    var released by mutableStateOf(false)
        private set
    var site by mutableStateOf<LayoutSite?>(null)
        private set
    // The last angle the player chose for an interchange. A tap away from
    // a highway uses it again. A second finger keeps it. Back or a finger
    // that lifts over a bar resets it.
    var degrees = 0
        private set

    val canBuild: Boolean get() = released && preview?.allowed == true
    // The town has not reached this layout yet. An interchange may still
    // show where it would go.
    val locked: Boolean get() = !session.reachedLayout(choice)

    override fun touch(stroke: Stroke, ended: Boolean) {
        val request = session.generation
        val contact = session.gesture
        val place = LayoutSite(choice, stroke, degrees)
        if (ended) degrees = place.degrees
        released = false
        session.enqueue {
            if (request != session.generation) return@enqueue
            val angle = (place.degrees * PI / 180).toFloat()
            val (x, y) = place.point.x.toFloat() to place.point.y.toFloat()
            val draft = session.ask { it.previewLayout(choice.index, x, y, place.reach, angle) }
            if (contact != session.gesture || (ended && request != session.generation)) return@enqueue
            if (session.tool !== this) return@enqueue
            preview = draft
            released = ended
            site = place
            if (ended) session.cue(if (canBuild) Cue.CHOOSE else Cue.REFUSED)
        }
    }

    // Turn a placed interchange by `by` degrees, as the iOS rotation menu
    // does. A highway sets the angle itself, so an aligned one stays.
    fun rotate(by: Int) {
        val place = site
        if (!choice.interchange || !released || place == null || preview?.aligned != false) return
        degrees = (place.degrees + by + 360) % 360
        session.touch(Stroke(place.point, place.zoom), ended = true)
    }

    fun build() {
        val draft = preview
        if (locked || session.tool !== this || !canBuild || draft == null) return
        clear()
        degrees = 0
        session.enqueue {
            session.commit(by = this) { it.buildLayout(draft.id) }
            session.cue(Cue.ROAD_BUILT)
            session.notice = null
        }
    }

    private fun clear() {
        preview = null
        released = false
        site = null
    }

    override fun cancelTouch() {
        if (preview != null) clear()
    }

    // A second finger keeps the last angle. A lift over a bar, Back, Undo,
    // Redo or a new tool resets it, as on iOS.
    override fun cancelTouch(navigating: Boolean) {
        if (!navigating) degrees = 0
        cancelTouch()
    }

    override val canGoBack: Boolean get() = preview != null

    // Back clears the preview and the last angle.
    override fun back(): Boolean {
        if (preview == null) return false
        session.cancelTouch()
        return true
    }

    // The line above the bar for an interchange: its heading, whether it
    // meets a highway and why it cannot be built.
    fun interchangeHint(draft: LayoutPreview): String {
        val heading = if (draft.aligned) "On highway" else "${site?.degrees ?: 0}°"
        if (locked) return "$heading · Preview only · Unlocks at level ${choice.level}"
        return when {
            draft.note == "On highway" -> "Aligned with highway · Through lanes connected"
            draft.allowed -> "${draft.note} · Open ends · Tap highway to align"
            else -> "$heading · ${draft.note}"
        }
    }

    override val hint: Hint
        get() {
            val draft = preview ?: return Hint(choice.hint)
            draft.finished?.takeUnless { choice.interchange }?.let { return Hint(it.words, refused = !draft.allowed) }
            val note = if (choice.interchange) interchangeHint(draft) else draft.note
            return if (draft.allowed) Hint("$note · ${price(draft.cost, draft.upkeep)}")
            else Hint(note, refused = true)
        }

    companion object {
        // Every layout, in the order of the web game's catalogue.
        val choices: List<LayoutChoice> by lazy { layoutCatalogue() }
    }
}

// What the layout catalogue keeps while the app runs: the group it shows.
class LayoutMemory {
    var group by mutableIntStateOf(0)
}

private val layoutMemories = WeakHashMap<Session, LayoutMemory>()

val Session.layoutMemory: LayoutMemory get() = layoutMemories.getOrPut(this, ::LayoutMemory)

// Open the layout tool with this choice. A layout the town has not
// reached opens only as a preview of an interchange.
fun Session.chooseLayout(choice: LayoutChoice, previewOnly: Boolean = false) {
    if (status == null || loading || !(reachedLayout(choice) || (previewOnly && choice.interchange))) return
    open(LayoutTool(this, choice))
}

// The town has reached the level of this layout.
fun Session.reachedLayout(choice: LayoutChoice): Boolean = choice.level <= (status?.level ?: 1u)

// Build the open layout, or the parallel road, which iOS also builds as
// a layout.
fun Session.buildLayout() {
    when (val open = tool) {
        is LayoutTool -> open.build()
        is ParallelTool -> open.build()
    }
}

fun Session.rotateInterchange(by: Int) {
    (tool as? LayoutTool)?.rotate(by)
}

// From the junction panel: preview this layout on the open junction,
// building nothing. Ported from the iOS `previewJunction`.
fun Session.previewJunction(choice: LayoutChoice) {
    val junction = tool as? JunctionTool ?: return
    val panel = junction.panel ?: return
    if (junction.busy) return
    val site = map?.snapshot?.junctions?.firstOrNull { it.node == panel.node } ?: return
    chooseLayout(choice)
    if (tool !is LayoutTool) return
    touch(site.layoutStroke, ended = true)
}

// The exact place of a junction, with the smallest snap radius.
internal val JunctionPoint.layoutStroke: Stroke get() = Stroke(Point(x.toDouble(), y.toDouble()), 6.0)
