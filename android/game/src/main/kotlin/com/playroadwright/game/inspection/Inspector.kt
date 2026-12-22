package com.playroadwright.game.inspection

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.letters.Letters
import com.playroadwright.game.letters.pickedLetter
import com.playroadwright.game.letters.pin
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.letters.receiveLetters
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.revealing
import com.playroadwright.game.map.world
import com.playroadwright.game.roads.RoadRemovalTool
import com.playroadwright.game.roads.removeRoads
import com.playroadwright.game.towns.Camera
import java.util.UUID
import uniffi.roadwright_native.InspectionFrame
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.Plot
import uniffi.roadwright_native.Status

// What Rust says about the thing under inspection. Make it off the main
// thread: it reads the building report.
class InspectionDetail(val frame: InspectionFrame) {
    val building: BuildingReport? = if (frame.report.isEmpty()) null else BuildingReport.read(frame.report)
    val title: String = building?.name ?: frame.note.substringBefore("\n")
    val summary: String? = frame.building?.summary ?: frame.note.split("\n", limit = 3).getOrNull(1)

    val canFollow: Boolean get() = frame.vehicle != null || frame.marks.isNotEmpty()

    // Rust always puts the person's current location last, including after arrival.
    private val located: Point? = frame.marks.takeIf { it.isNotEmpty() }?.let { it.point(it.size - 3) }

    // Where the subject is now: x then y in `at`, with `pose` to work out a
    // vehicle. False when it is not on the map. The map asks at every
    // frame with its own pose and array, so this makes nothing new.
    fun locate(status: Status, blend: Float, pose: VehiclePose, at: FloatArray): Boolean {
        val row = frame.vehicle
        if (row != null) {
            val i = row.toInt() * VehiclePose.STRIDE
            if (i >= status.positions.size) return false
            pose.place(status.positions, status.motion, i, blend)
            at[0] = pose.x
            at[1] = pose.y
            return true
        }
        val point = located ?: return false
        at[0] = point.x.toFloat()
        at[1] = point.y.toFloat()
        return true
    }

    fun position(status: Status, blend: Float): Point? {
        val at = FloatArray(2)
        return if (locate(status, blend, VehiclePose(), at)) Point(at[0].toDouble(), at[1].toDouble()) else null
    }
}

// A place in a list of x, y pairs or triples, from the index of its x.
fun List<Float>.point(at: Int) = Point(this[at].toDouble(), this[at + 1].toDouble())

// What the card over the map shows. A new pick makes a new one.
data class Inspector(
    // A pick may be waiting in the input queue when the player opens a tool.
    val request: UUID? = null,
    // Where the card is on the screen, in points.
    val sheet: Bounds? = null,
    val pickedPoint: Point? = null,
    // Close an envelope when answered. Ordinary person inspections stay open.
    val letterWriter: String? = null,
    val detail: InspectionDetail? = null,
    val back: BuildingReport? = null,
    val following: Boolean = false,
    val expanded: Boolean = false,
    val people: Boolean = false,
    // The map shows the freight route that a noise letter is about, with
    // the letter folded away.
    val routeOnly: Boolean = false,
) {
    // The freight behind a noise letter, x and y in turn, once the letter is
    // read from its pin. A writer opened another way keeps the usual way to
    // work.
    val freight: List<Float>
        get() = detail?.frame?.takeIf { it.noiseRoute.size >= 4 && it.writer != null && it.writer == letterWriter }?.noiseRoute.orEmpty()

    fun received(result: InspectionDetail?, id: UUID): Inspector {
        if (request != id) return this
        if (result == null) return Inspector()
        val next = copy(detail = result, expanded = expanded || detail == null && result.frame.road != null)
        // The letter comes back when its route is gone.
        return if (routeOnly && next.freight.isEmpty()) next.opened(true) else next
    }

    // Unfold the details, or fold them away.
    fun opened(on: Boolean) = copy(expanded = on, routeOnly = routeOnly && !on)

    // Only a moving subject needs a new frame at every tick.
    fun needsRefresh(from: ULong, to: ULong): Boolean {
        val detail = detail ?: return false
        return detail.canFollow || from / 5u != to / 5u
    }

    companion object {
        fun begin(pick: InspectionRequest, back: BuildingReport?): Inspector = Inspector(
            request = UUID.randomUUID(),
            back = back,
            pickedPoint = (pick as? InspectionRequest.Map)?.let { Point(it.x.toDouble(), it.y.toDouble()) },
            expanded = pick is InspectionRequest.Entity,
            people = pick is InspectionRequest.Entity && back == null,
        )
    }
}

// The inspector and the letters, beside the tools. Make one with the
// session and use it from the session's thread.
class Inspection(internal val session: Session) : Session.Watcher {
    // The plot of a building on the map, which says how it looks.
    fun plot(building: BuildingReport): Plot? = session.map?.lots?.firstOrNull {
        it.plot.x.toDouble() == building.point.x && it.plot.y.toDouble() == building.point.y
    }?.plot

    var inspector by mutableStateOf(Inspector())
    var letters by mutableStateOf(Letters())
        internal set
    // The order of the people on the card of the last building.
    private var order by mutableStateOf(PeopleOrder())

    // Runs in the queue once Rust knows the new pick, or that there is none.
    var picked: suspend () -> Unit = {}

    init {
        session.watch(this)
    }

    // A card shows above the play bar.
    val showing: Boolean get() = inspector.detail != null || letters.reading != null

    // A tap on the map with no tool open, in points of the screen. An
    // envelope or a heart wins over what lies under it.
    fun tap(screen: Point, camera: Camera, center: Point) {
        letters.hit(screen, camera, center)?.let {
            readMark(it)
            return
        }
        val stroke = Stroke(camera.world(screen, center), camera.zoom)
        inspect(InspectionRequest.Map(stroke.point.x.toFloat(), stroke.point.y.toFloat(), stroke.inspectionReach))
    }

    fun inspect(request: InspectionRequest, back: BuildingReport? = null) {
        if (session.tool != null || session.loading || session.map == null) return
        closeThanks()
        val begun = Inspector.begin(request, back)
        inspector = begun
        val id = begun.request!!
        session.enqueue {
            if (inspector.request != id) return@enqueue
            val detail = session.ask { game -> game.inspect(request)?.let(::InspectionDetail) }
            receive(detail, id)
            picked()
            if (inspector.request != id) return@enqueue
            detail?.frame?.writer?.let { letters = letters.copy(lastWriter = it) }
            session.cue(Cue.LOOK)
        }
    }

    private fun receive(detail: InspectionDetail?, id: UUID) {
        inspector = inspector.received(detail, id)
        if (inspector.request != id) return
        val building = detail?.building ?: return
        order = order.next(building.id, detail.frame.building?.people.orEmpty().map { it.id })
    }

    // Who lives or works in the building on the card.
    fun people(detail: InspectionDetail): List<PersonRow> = detail.people(order)

    fun dismiss() {
        closeThanks()
        if (inspector.request == null) return
        inspector = Inspector()
        session.enqueue {
            session.ask { it.inspect(InspectionRequest.Clear) }
            picked()
        }
    }

    private fun closeThanks() {
        if (letters.reading != null) letters = letters.copy(reading = null)
    }

    // System Back: back to the building of a resident or worker, or close.
    // False when no card shows.
    fun back(): Boolean {
        if (!showing) return false
        if (inspector.back != null) backToBuilding() else dismiss()
        return true
    }

    fun inspectPerson(id: String) {
        val building = inspector.detail?.building ?: return
        inspect(InspectionRequest.Entity(id), building)
    }

    fun backToBuilding() {
        val building = inspector.back ?: return
        inspect(InspectionRequest.Entity(building.id))
    }

    // Move on the card of a building: the building tool picks it, ready
    // for its new spot. Ported from the iOS moveInspectedBuilding.
    fun moveInspected() {
        val building = inspector.detail?.building ?: return
        session.buildings(BuildingTool.Mode.Move)
        session.touch(Stroke(building.point, session.camera?.zoom ?: 1.0), ended = true)
    }

    // Demolish on the card of a building: the bulldozer picks it, waiting
    // for Remove. Back or Cancel there gives this card back as it was.
    // Ported from the iOS demolishInspectedBuilding.
    fun demolishInspected() {
        if (session.tool != null || session.loading) return
        val building = inspector.detail?.building ?: return
        // The card keeps only what it needs, not the whole report.
        val id = building.id
        val expanded = inspector.expanded
        val people = inspector.people
        session.removeRoads()
        (session.tool as? RoadRemovalTool)?.pick(building.point, id) {
            inspect(InspectionRequest.Entity(id))
            inspector = inspector.copy(expanded = expanded, people = people)
        }
    }

    fun toggleFollowing() {
        if (inspector.detail?.canFollow != true) return
        val following = !inspector.following
        inspector = inspector.copy(
            following = following, expanded = inspector.expanded && !following,
            routeOnly = inspector.routeOnly && !following)
        if (following) followSelection()
    }

    fun stopFollowing() {
        if (inspector.following) inspector = inspector.copy(following = false)
    }

    fun followSelection() {
        if (!inspector.following) return
        val status = session.status ?: return
        focus(inspector.detail?.position(status, 1f) ?: return)
    }

    fun focus(point: Point) {
        val next = Camera(point.x, point.y, maxOf(1.5, session.camera?.zoom ?: 0.0))
        if (session.camera != next) session.camera = next
    }

    // The camera that brings what is inspected out from under the card at
    // `sheet`, in points of the map view.
    fun revealing(camera: Camera, center: Point, sheet: Bounds): Camera {
        val detail = inspector.detail ?: return camera
        if (inspector.routeOnly) return showing(inspector.freight, camera, center, sheet)
        val status = session.status ?: return camera
        // A letter is about its pin, wherever its writer is now.
        val point = pickedLetter?.pin ?: detail.building?.point ?: detail.position(status, 1f)
            ?: inspector.pickedPoint ?: return camera
        return camera.revealing(point, sheet, center)
    }

    // Where the map went to show a freight route. It fits the route again as
    // the card folds, until the player moves the map.
    private var routeView: Camera? = null

    // Show the route behind a noise letter alone, or the letter again.
    fun toggleRoute() {
        if (inspector.freight.isEmpty()) return
        routeView = null
        inspector = if (inspector.routeOnly) inspector.opened(true)
            else inspector.copy(routeOnly = true, expanded = false, following = false)
    }

    private fun showing(route: List<Float>, camera: Camera, center: Point, sheet: Bounds): Camera {
        if (routeView != null && routeView != camera) return camera
        return camera.showing(route, sheet, center).also { routeView = it }
    }

    // The card for the steps under way, with the pick it answers. It shows
    // with their status, so the card never runs ahead of the map.
    private var answer: Pair<UUID, InspectionDetail?>? = null

    override suspend fun stepping(from: Status, to: Status) {
        answer = null
        val id = inspector.request ?: return
        if (!inspector.needsRefresh(from.tick, to.tick)) return
        // An unchanged frame keeps its detail, so nothing reads the report or
        // draws again.
        val current = inspector.detail
        val detail = session.ask { game ->
            game.inspect(InspectionRequest.Refresh)?.let { if (it == current?.frame) current else InspectionDetail(it) }
        }
        answer = id to detail
    }

    override fun shown(previous: Status?, status: Status) {
        answer?.let { (id, detail) -> receive(detail, id) }
        answer = null
        status.mail?.let { receiveLetters(it, previous?.tick) }
        followSelection()
    }

    override fun interrupted() = dismiss()
}
