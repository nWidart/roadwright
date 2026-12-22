package com.playroadwright.game.roads.highways

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.RoadOptions
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import kotlin.math.hypot
import uniffi.roadwright_native.RampKerb
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.StreetStart

// The two guided ramps. Ported from the ramp modes of the iOS road tool.
enum class RampMode(val title: String) {
    EXIT("Add exit"),
    ENTRANCE("Add entrance"),
}

// Where a ramp leaves or joins a highway: a point on the kerb of a level
// highway, its height and the way traffic runs there. Ported from the
// iOS RampSite.
class RampSite(val point: Point, val level: Int, val direction: Point) {
    // Both ramps sit to the right of traffic. An entrance starts upstream.
    fun suggestion(entering: Boolean): Point {
        val along = if (entering) -120.0 else 120.0
        return Point(
            point.x + direction.x * along - direction.y * 48,
            point.y + direction.y * along + direction.x * 48)
    }

    fun problem(end: Point, entering: Boolean, draft: StreetPreview?): String? {
        val dx = end.x - point.x
        val dy = end.y - point.y
        val along = (dx * direction.x + dy * direction.y) * if (entering) -1 else 1
        val across = dy * direction.x - dx * direction.y
        if (hypot(dx, dy) < 30) return "Too short · Move at least 30 m from the highway"
        if (across <= 0) return "Stay on the right of the traffic arrows"
        if (along < hypot(dx, dy) / 2) {
            return if (entering) "Start farther behind the merge · Keep within 60°"
            else "End farther ahead of the exit · Keep within 60°"
        }
        if (draft == null) return "Move the ramp end farther from the highway"
        if (!draft.allowed) return draft.note
        if (draft.fromLevel != level) return "Choose a level stretch away from the bridge"
        if (!draft.pinHasLane) return "No room for a speed-change lane · Move away from the junction"
        return null
    }

    companion object {
        // The point of a highlighted kerb nearest the finger, within its
        // reach. With `road`, only that road's kerbs count.
        fun nearest(stroke: Stroke, kerbs: List<RampKerb>, road: UInt?): RampSite? {
            var best: RampSite? = null
            var reach = maxOf(8.0, stroke.reach.toDouble())
            val finger = stroke.point
            for (kerb in kerbs) {
                if (road != null && kerb.road != road) continue
                val points = kerb.points
                for (i in 2 until points.size - 1 step 2) {
                    val ax = points[i - 2].toDouble()
                    val ay = points[i - 1].toDouble()
                    val dx = points[i] - ax
                    val dy = points[i + 1] - ay
                    val length = hypot(dx, dy)
                    if (length <= 0) continue
                    val unit = Point(dx / length, dy / length)
                    val along = (finger.x - ax) * unit.x + (finger.y - ay) * unit.y
                    val distance = minOf(length, maxOf(0.0, along))
                    val point = Point(ax + distance * unit.x, ay + distance * unit.y)
                    val gap = hypot(point.x - finger.x, point.y - finger.y)
                    if (gap > reach) continue
                    reach = gap
                    best = RampSite(point, kerb.level, unit)
                }
            }
            return best
        }
    }
}

// The guided exit or entrance. Tap a highlighted highway edge: the first
// curve is a suggestion. Then tap a town road to connect the ramp, or
// tap elsewhere to move its end. Build places it with its speed-change
// lane. Back lets the player move the highway attachment. Ported from
// the iOS ramp modes of the road tool and `aimRamp` and `buildRamp`.
class RampTool(private val session: Session, val mode: RampMode) : Tool {
    var site by mutableStateOf<RampSite?>(null)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    var canBuild by mutableStateOf(false)
        private set
    var preview by mutableStateOf<StreetPreview?>(null)
        private set
    private val entering = mode == RampMode.ENTRANCE

    init {
        session.selectSlipRoad()
    }

    // The only road whose kerbs count for the next pick, as from the
    // inspector. Any highlighted kerb counts when it is null.
    private var pickOnly: UInt? = null

    // Aim at `stroke` from outside a touch, such as from the inspector.
    internal fun aimFrom(stroke: Stroke, road: UInt) {
        pickOnly = road
        session.touch(stroke, ended = true)
    }

    override fun touch(stroke: Stroke, ended: Boolean) {
        val road = pickOnly
        pickOnly = null
        val request = session.generation
        canBuild = false
        session.enqueue {
            val map = session.map
            if (request != session.generation || map == null) return@enqueue
            val picking = site == null
            val found = site ?: RampSite.nearest(stroke, map.snapshot.rampKerbs, road)
            if (found == null) {
                preview = null
                site = null
                problem = "Choose a highlighted edge away from slopes and junctions"
                if (ended) session.cue(Cue.REFUSED)
                return@enqueue
            }
            val end = if (picking) found.suggestion(entering) else stroke.point
            val (draft, refusal) = plan(found, end, stroke.reach)
            if (request != session.generation) return@enqueue
            preview = draft
            site = if (ended || !picking) found else null
            problem = refusal
            canBuild = ended && refusal == null
            if (ended) session.cue(if (refusal == null) Cue.CHOOSE else Cue.REFUSED)
        }
    }

    // The ramp from the highway to `end`, at the height of the road there,
    // and why it cannot be built, if it cannot.
    private suspend fun plan(site: RampSite, end: Point, reach: Float): Pair<StreetPreview?, String?> =
        session.ask { game ->
            val level = game.rampTargetLevel(end.x.toFloat(), end.y.toFloat(), reach)
            if (level == null) {
                game.cancelStreet()
                return@ask null to "Two levels here · Aim farther along the road"
            }
            val options = RoadOptions(startLevel = site.level, level = level, flipped = entering)
            val start = StreetStart(site.point.x.toFloat(), site.point.y.toFloat(), options.startLevel)
            val draft = game.planStreet(
                start, end.x.toFloat(), end.y.toFloat(), reach, StreetShape.Follow, options.settings)
            draft to site.problem(end, entering, draft)
        } ?: (null to null)

    fun build() {
        val draft = preview
        if (session.tool !== this || !canBuild || draft == null) return
        clear()
        session.enqueue {
            session.commit(by = this) { it.buildStreet(draft.id) }
            session.cue(Cue.ROAD_BUILT)
        }
    }

    override fun cancelTouch() {
        clear()
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    private fun clear() {
        site = null
        problem = null
        canBuild = false
        preview = null
    }

    override val canGoBack: Boolean get() = site != null

    // Back drops the highway attachment, so the next tap picks another.
    // With none, Back closes the tool, as Close in the bar says.
    override fun back(): Boolean {
        if (!canGoBack) return false
        session.cancelTouch()
        return true
    }

    override val hint: Hint
        get() {
            problem?.let { return Hint(it, refused = true) }
            val draft = preview
            if (site == null || draft == null) {
                val none = session.map?.snapshot?.rampKerbs?.isEmpty() == true
                return Hint(
                    if (none) "Build a level motorway or expressway first"
                    else "Tap a highlighted highway edge · Arrows show traffic")
            }
            val lane = if (entering) "Acceleration lane" else "Deceleration lane"
            val end = if (draft.snapped) "Connected · ${RoadOptions.name(draft.toLevel)}"
            else "Open end · Tap a road to connect"
            return Hint("$lane · $end · $${draft.cost}${upkeepNote(draft.upkeep)}")
        }

    companion object {
        // The road every ramp is built as. It opens at a city level.
        val slipRoad: RoadChoice? by lazy { StreetTool.roads.firstOrNull { it.name == "Slip road" } }
    }
}

// The town has reached the level of the slip road.
val Session.rampsOpen: Boolean
    get() {
        val slip = RampTool.slipRoad ?: return false
        return slip.level <= (status?.level ?: 1u)
    }

// Whether `road` has a kerb a ramp can start from.
fun Session.offersRamps(road: UInt): Boolean = map?.snapshot?.rampKerbs?.any { it.road == road } == true

// Ramps and slips are built as the slip road.
internal fun Session.selectSlipRoad() {
    val slip = RampTool.slipRoad ?: return
    enqueue { if (ask { it.selectRoad(slip.index, false) } != true) throw EditError() }
}

// Open the exit or entrance tool. From an inspected road, pass the road
// and the point that was tapped, to start at its nearest kerb.
fun Session.beginRamp(mode: RampMode, road: UInt? = null, point: Point? = null) {
    if (loading || !rampsOpen) return
    keepRoadOptions()
    val ramp = RampTool(this, mode)
    open(ramp)
    if (road != null && point != null) ramp.aimFrom(Stroke(point, camera?.zoom ?: 1.0), road)
}

fun Session.buildRamp() {
    (tool as? RampTool)?.build()
}

// The inspector's road card offers the ramps of the road it shows.
fun Inspection.showsRamps(road: UInt): Boolean = session.rampsOpen && session.offersRamps(road)

fun Inspection.beginRamp(mode: RampMode, road: UInt, point: Point?) = session.beginRamp(mode, road, point)
