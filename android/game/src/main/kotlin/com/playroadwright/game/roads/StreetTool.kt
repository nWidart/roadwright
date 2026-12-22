package com.playroadwright.game.roads

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.advanced.roadEdits
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import kotlin.math.hypot
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.StreetStart
import uniffi.roadwright_native.StreetTarget
import uniffi.roadwright_native.roadCatalogue

// Draw streets by tap and by drag. `start` is the pin the next street
// grows from. With `paired`, a divided highway builds both carriageways
// at once along the median. Ported from the street part of the iOS
// session.
class StreetTool(private val session: Session, choice: RoadChoice = roads[0], paired: Boolean = false) : Tool {
    var road by mutableStateOf(choice)
        private set
    var paired by mutableStateOf(paired)
        private set
    private val memory = session.roadMemory
    // The road options sheet changes these while the tool is open. They
    // outlast the tool until Done.
    var options: RoadOptions
        get() = memory.options
        set(value) {
            memory.options = value
        }
    var start by mutableStateOf<Point?>(null)
        private set
    var preview by mutableStateOf<StreetPreview?>(null)
        private set
    var target by mutableStateOf<StreetTarget?>(null)
        private set
    var corner by mutableStateOf<Point?>(null)
        private set
    // A one-way road that is not half of a divided highway.
    val singleOneWay: Boolean get() = road.oneWay && !paired
    // Whether the last preview met a road or a guide, so the tick sounds
    // once when it starts to.
    private var snapped = false

    private fun highlightSnap(connected: Boolean) {
        if (connected && !snapped) session.cue(Cue.TICK)
        snapped = connected
    }

    init {
        select(choice, paired)
    }

    // Switch to another kind of road. A divided highway snaps to its
    // median, so keep the pin only when the next road uses the same kind
    // of anchor. It sounds as opening the tool does, as on iOS.
    fun choose(choice: RoadChoice, paired: Boolean) {
        if (paired == this.paired) session.cancelTouch() else clearStart()
        session.cue(Cue.CHOOSE)
        road = choice
        this.paired = paired
        select(choice, paired)
    }

    private fun select(choice: RoadChoice, paired: Boolean) = session.enqueue {
        memory.group = choice.group.toInt()
        options = options.copy(
            busLanes = minOf(choice.maxBusLanes, options.busLanes), flipped = choice.oneWay && !paired && options.flipped)
        if (session.ask { it.selectRoad(choice.index, paired) } != true) throw EditError()
    }

    // Drop stale motion, never a release. Read the pin inside the queue so
    // quick taps extend the street that the preceding tap actually built.
    override fun touch(stroke: Stroke, ended: Boolean) {
        val request = session.generation
        val contact = session.gesture
        val median = paired
        session.enqueue {
            if (!ended && request != session.generation) return@enqueue
            if (ended) snapped = false
            val point = stroke.point
            // Once Rust has started, show the result until the next one
            // arrives. A fast drag can otherwise starve every preview.
            // Never show it after a release, cancellation or tool change.
            var drawingOptions = options
            var origin = start
            if (origin == null) {
                val direct = stroke.drawsFromOrigin && !median && road.group != 2u
                val aim = if (direct) stroke.origin else point
                val settings = options.settings
                val snap = session.ask { it.aimStreet(aim.x.toFloat(), aim.y.toFloat(), stroke.reach, settings) }
                if (!ended && contact != session.gesture) return@enqueue
                if (snap == null || !snap.allowed) {
                    target = if (ended) null else snap
                    if (ended) {
                        session.cue(Cue.REFUSED)
                        session.notice = snap?.note ?: "Choose a starting point"
                    }
                    return@enqueue
                }
                val pin = Point(snap.x.toDouble(), snap.y.toDouble())
                if (direct) {
                    drawingOptions = drawingOptions.pin(snap.level)
                    origin = pin
                    if (target != null) target = null
                } else if (ended) {
                    target = null
                    options = options.pin(snap.level)
                    start = pin
                    session.cue(Cue.ROAD_START)
                    session.notice = null
                    return@enqueue
                } else {
                    target = snap
                    highlightSnap(stroke.dragged && (snap.snapped || snap.guides.isNotEmpty()))
                    return@enqueue
                }
            }
            // Dragging back cancels. A tap near the pin can still close a
            // gap if it lands on a different road, even after zooming out.
            val near = stroke.near(origin)
            // A snap can move the start sideways. Measure a traced bow
            // against the finger path so that offset never creates a bend.
            val shape = drawingOptions.shape(stroke, start ?: stroke.origin)
            val draft = if (near && (stroke.dragged || median || point == origin)) {
                null
            } else {
                val distance = hypot(point.x - origin.x, point.y - origin.y).toFloat()
                val reach = if (near) minOf(stroke.reach, distance / 2) else stroke.reach
                val from = StreetStart(origin.x.toFloat(), origin.y.toFloat(), drawingOptions.startLevel)
                val settings = drawingOptions.settings
                session.ask { it.planStreet(from, point.x.toFloat(), point.y.toFloat(), reach, shape, settings) }
            }
            if (!ended && contact != session.gesture) return@enqueue
            if (near && (draft?.allowed != true || !draft.snapped)) {
                snapped = false
                preview = null
                corner = null
                if (ended && !stroke.dragged) {
                    start = null
                    options = options.stop()
                }
                return@enqueue
            }
            if (!ended) {
                preview = draft
                highlightSnap(stroke.dragged && draft?.onGuide == true)
                val control = (shape as? StreetShape.Bend)?.let { Point(it.x.toDouble(), it.y.toDouble()) }
                if (corner != control) corner = control
                return@enqueue
            }
            preview = null
            corner = null
            if (draft == null || !draft.allowed || draft.line.size < 4) {
                session.cue(Cue.REFUSED)
                session.notice = draft?.summary ?: "Move the endpoint"
                if (start == null) {
                    start = origin
                    options = drawingOptions
                }
                return@enqueue
            }
            val segment = StreetSegment.of(draft, origin, median, options.pinKind)
            session.commit(segment, by = this) { it.buildStreet(draft.id) }
            start = segment.end.point
            options = options.restore(segment.end, oneWay = singleOneWay)
            session.cue(Cue.ROAD_BUILT)
            session.notice = null
        }
    }

    override fun cancelTouch() {
        snapped = false
        target = null
        preview = null
        corner = null
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    override val canGoBack: Boolean get() = start != null

    // Back drops the pin and the preview.
    override fun back(): Boolean {
        if (start == null && preview == null && target == null) return false
        clearStart()
        return true
    }

    fun clearStart() {
        session.cancelTouch()
        session.enqueue {
            start = null
            options = options.stop()
            session.notice = null
        }
    }

    // Undo puts the pin back where the undone street began. Redo puts it
    // where the street ended. Undo keeps the height the player chose for
    // the next point, so a climb can be tried again.
    override fun replayed(redo: Boolean, note: Any?) {
        val pin = (note as? StreetSegment)?.takeIf { it.paired == paired }?.let { if (redo) it.end else it.start }
        start = pin?.point
        options = when {
            pin == null -> options.stop()
            redo -> options.restore(pin, oneWay = singleOneWay)
            else -> options.restore(pin, oneWay = singleOneWay).copy(level = options.level)
        }
    }

    override val hint: Hint?
        get() {
            if (start != null && !options.continuing && preview == null && session.notice == null) return null
            preview?.let { draft ->
                val roads = if (options.assisted) session.map?.snapshot?.roads.orEmpty() else emptyList()
                val text = draft.feedback(roads)
                return if (draft.allowed) Hint("$text · ${dollars(draft.cost, signed = false)}${upkeepNote(draft.upkeep)}") else Hint(text, true)
            }
            session.notice?.let { return Hint(it) }
            val level = target?.level ?: options.level
            return Hint((if (level > 0) RoadOptions.name(level) + " · " else "") + streetHint)
        }

    private val streetHint: String
        get() {
            target?.let { return if (it.allowed && !it.snapped && it.guides.isNotEmpty()) "Aligned" else it.note }
            if (options.continuing) return "Continue from + or choose New street"
            if (paired) return "Tap the centre of the divided highway"
            if (options.flipped) return "Traffic runs back towards the start"
            if (road.oneWay) return "Draw in the direction of traffic"
            if (road.group == 2u) return "Tap the start · Drag to bend"
            return "Drag to build or tap both ends · Hold to aim"
        }

    companion object {
        // Every kind of road, in the order of the web game's catalogue.
        val roads: List<RoadChoice> by lazy { roadCatalogue() }
    }
}

// Open the street tool with this road, or switch the open one to it. A
// road the town has not reached yet does nothing, and only a divided
// highway can build both ways. Reshape uses the road chosen last.
fun Session.street(choice: RoadChoice = StreetTool.roads[0], paired: Boolean = false) {
    val level = status?.level ?: return
    if (loading || choice.level > level || (paired && !choice.divided)) return
    roadEdits.road = choice
    (tool as? StreetTool)?.choose(choice, paired) ?: run {
        keepRoadOptions()
        open(StreetTool(this, choice, paired))
    }
}

// The road height bar shows while the street tool draws, once raised
// roads are open, as on iOS.
val Session.showsRoadHeights: Boolean get() = tool is StreetTool && canElevate && !loading

// Set the height of the start, or of the next point once a pin is down.
fun Session.chooseRoadHeight(level: Int) {
    if (!showsRoadHeights || level !in 0..2) return
    cancelTouch()
    // Let a released stroke finish before setting the next height.
    enqueue {
        val street = tool as? StreetTool ?: return@enqueue
        if (!showsRoadHeights) return@enqueue
        street.options = street.options.copy(level = level)
        cue(Cue.CHOOSE)
    }
}
