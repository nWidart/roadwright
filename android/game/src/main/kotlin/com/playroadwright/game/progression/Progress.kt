package com.playroadwright.game.progression

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.TownBooks
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.available
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.junctions.junctions
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.overlays.mapLayer
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.TownError
import java.util.UUID
import kotlin.coroutines.cancellation.CancellationException
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.DayLink
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.GuideStep
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.LevelUpWindow
import uniffi.roadwright_native.NewTool
import uniffi.roadwright_native.NewUnlock
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.QueuePeak
import uniffi.roadwright_native.RoadReport
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.TownGlance
import uniffi.roadwright_native.TownProgress
import uniffi.roadwright_native.TownVital

// How the town is doing beside the tools: the level and its reward, the
// day report, the commute comparison, free build and the land. Ported
// from the parts of the iOS Session that hold them. Make one with the
// session, and use it from the session's thread.
class Progress(val session: Session, val inspection: Inspection) : Session.Watcher {
    // The map layers, which some steps open and the commute banner hides
    // under. Made first, so they read a step before the banners do.
    val layers = MapLayers(session)

    // The windows of the levels reached and not closed yet, in order. A tool
    // or a sheet can hide a window while the town plays on to the next level.
    private var levelUps by mutableStateOf(emptyList<LevelUpWindow>())

    // The level just reached, until the player closes its window. The day
    // report waits under it.
    val levelUp: LevelUpWindow? get() = levelUps.firstOrNull()

    fun closeLevelUp() {
        levelUps = levelUps.drop(1)
    }

    internal fun reached(level: LevelUpWindow) {
        levelUps += level
    }

    // The player folded the guide of a made-up town. The street sketch
    // goes with it, as on the web.
    var guideFolded by mutableStateOf(false)
        private set

    fun foldGuide(folded: Boolean) {
        guideFolded = folded
        if (folded) session.streetSketch.hide()
    }

    fun announced(notice: DailyNotice) {
        val current = daily ?: return
        if (current.id == notice.id && !current.announced) daily = current.copy(announced = true)
    }

    var daily by mutableStateOf<DailyNotice?>(null)
    var commutes by mutableStateOf<CommuteFeedback>(CommuteFeedback.Waiting)

    // A town with limited buildings has missions. One with unlimited
    // buildings has none.
    val missions: Boolean get() = session.deck.limited

    init {
        session.watch(this)
    }

    // What the steps under way bring, read in the queue before they show.
    // It shows with their status, as on iOS, where the play tick reads it.
    private class Stepped(val leveled: Boolean, val levelUp: LevelUpWindow?, val daily: DailyNotice?)

    private var stepped: Stepped? = null

    // The commute banner of the town left for a sandbox. It comes back with
    // the town.
    private var aside: CommuteFeedback = CommuteFeedback.Waiting

    // Counts the towns opened, so that a read queued for one town never
    // lands on the next.
    private var opened = 0

    override suspend fun stepping(from: Status, to: Status) {
        stepped = null
        val leveled = to.level > from.level
        // Rust hands a reward over once. The words of its window are those
        // of this moment, so read both at once.
        val next = if (leveled) session.ask { game -> game.takeReward()?.let(game::levelUpWindow) } else null
        val midnight = to.midnight
        val daily = midnight?.report?.let { DailyNotice(it, midnight.revision) }
        stepped = Stepped(leveled, next, daily)
    }

    override fun shown(previous: Status?, status: Status) {
        val step = stepped
        stepped = null
        if (previous == null) {
            opened += 1
            levelUps = emptyList()
            guideFolded = false
            daily = null
            // The session still says whether the town before was a sandbox.
            // Only the town left for it opens next.
            if (session.sandbox) {
                commutes = aside
            } else {
                aside = commutes
                commutes = CommuteFeedback.Waiting
            }
            return
        }
        if (step != null) {
            if (step.leveled) {
                step.levelUp?.let(::reached)
                session.cue(Cue.UNLOCK)
            }
            step.daily?.let { daily = it }
        }
        if (commutes.needsSample(previous.tick, status.tick)) {
            later {
                val (sample, edits) = session.ask { it.comparison() to it.roadEdits() } ?: return@later
                // The player may have closed it during the read.
                commutes = commutes.receive(sample, edits)
            }
        }
    }

    // Read Rust after the new status shows, in the queue, so that showing
    // it never waits for the read or fails on it. A town opened since
    // drops what was read. A read that fails keeps what showed before and
    // leaves the town playing.
    internal fun later(read: suspend () -> Unit) {
        val town = opened
        session.enqueue { if (town == opened) attempt { read() } }
    }

    // The town plays, with no tool open.
    private val playBar: Boolean get() = session.tool == null && !session.loading

    // A step read from this map can still be taken.
    private fun ready(survey: MapPaths) = playBar && survey === session.map

    // The inspector's card is open, or opening.
    private val inspecting: Boolean get() = inspection.inspector.request != null

    // The inspector's card or a letter covers the map.
    private val covered: Boolean get() = inspecting || inspection.letters.reading != null

    // The level of the button at the top, or null while it hides. It
    // shows with the menu open too, but never in a sandbox.
    val visibleLevel: UInt?
        get() = if (playBar && !session.sandbox && missions && !covered && levelUp == null) session.status?.level else null

    val visibleLevelUp: LevelUpWindow? get() = if (playBar) levelUp else null

    val visibleDay: DailyNotice? get() = if (playBar && levelUp == null && !inspecting) daily else null

    val visibleCommutes: CommuteSample?
        get() {
            val sample = (commutes as? CommuteFeedback.Showing)?.sample ?: return null
            return if (playBar && levelUp == null && daily == null && !covered && layers.shownLayer == null) sample else null
        }

    // Time the day report was on screen while the town played. A cancelled
    // timer may finish after a reward or a town change.
    fun passDay(elapsed: Duration, id: UUID) {
        val notice = daily ?: return
        if (notice.id != id) return
        daily = if (elapsed >= notice.remaining) null else notice.copy(remaining = notice.remaining - elapsed)
    }

    // Whether the note of a day still leads somewhere. A junction does not
    // once the roads changed.
    fun leads(notice: DailyNotice): Boolean = when (notice.report.note?.link) {
        null -> false
        is DayLink.Junction -> notice.revision == session.map?.snapshot?.revision
        DayLink.RoadReport -> true
    }

    // Show the worst junction of the day. The road report is a page of the
    // app's own.
    fun locateWorst(notice: DailyNotice) {
        val worst = notice.report.note?.link as? DayLink.Junction ?: return
        if (visibleDay?.id != notice.id || !leads(notice)) return
        focus(worst.x, worst.y)
        daily = null
    }

    // Take the step a goal suggests, on the map the goals were read from.
    // Answers whether it was taken.
    fun guide(step: NextStep, survey: MapPaths): Boolean {
        if (!ready(survey) || !guides(step)) return false
        // A building with no cards left cannot be placed.
        if (step is NextStep.Place && session.deck.choices.none { it.model == step.model && it.available }) return false
        when (step) {
            NextStep.Road -> session.street()
            is NextStep.Place -> session.buildings(BuildingTool.Mode.Place(step.model))
            is NextStep.Inspect -> {
                focus(step.x, step.y)
                inspection.inspect(InspectionRequest.Map(step.x, step.y, 1f))
            }
            is NextStep.Resident -> inspection.inspect(InspectionRequest.Entity(step.id))
            is NextStep.Locate -> focus(step.x, step.y)
            NextStep.Run, NextStep.Wait -> session.play(session.speed)
            NextStep.Access -> layers.showLayer(MapLayer.ACCESS)
            NextStep.Logistics -> layers.showLayer(MapLayer.LOGISTICS)
            else -> {}
        }
        return true
    }

    // Show the congestion layer on the map the overview was read from.
    fun showCongestion(survey: MapPaths): Boolean {
        if (!ready(survey)) return false
        layers.showLayer(MapLayer.CONGESTION)
        return true
    }

    // Show where a number of the overview comes from, or hide it again.
    fun show(vital: TownVital): Boolean {
        val layer = vital.layer.mapLayer
        if (!playBar || layer == null) return false
        layers.showLayer(if (layers.shownLayer == layer) null else layer)
        return true
    }

    // Centre the overview's queue and show the traffic flow there, as the
    // iOS Lane delay does, on the map the overview was read from.
    fun showLaneDelay(queue: QueueAdvice, survey: MapPaths): Boolean {
        if (!guide(NextStep.Locate(queue.x, queue.y), survey)) return false
        layers.showLayer(MapLayer.FLOW)
        return true
    }

    private fun focus(x: Float, y: Float) = inspection.focus(Point(x.toDouble(), y.toDouble()))

    // Take the step of a button on the goal card, on the map the card was
    // read from. Answers whether it was taken. A card that opens is moved
    // clear of the map's middle: to the left on a phone on its side, up
    // otherwise.
    suspend fun take(step: GuideStep, survey: MapPaths, compactHeight: Boolean = false): Boolean {
        val target = when (step) {
            is GuideStep.Step -> step.step
            is GuideStep.People -> NextStep.Inspect(step.x, step.y)
            is GuideStep.Follow -> NextStep.Resident(step.id)
            GuideStep.RunFast -> {
                if (!ready(survey)) return false
                session.play(Playback.Speed.FAST)
                return true
            }
            GuideStep.ReviewTraffic -> return showWorstDelay(survey)
        }
        if (!guide(target, survey)) return false
        when (target) {
            is NextStep.Inspect ->
                inspection.inspector = inspection.inspector.copy(expanded = true, people = step is GuideStep.People)
            is NextStep.Resident -> {
                val request = inspection.inspector.request
                // Wait for the card the step asked for, not for later steps.
                session.enqueue {}.join()
                val status = session.status
                if (inspection.inspector.request != request || status == null) return false
                inspection.focus(inspection.inspector.detail?.position(status, 1f) ?: return false)
                if (step is GuideStep.Follow) {
                    if (!inspection.inspector.following) inspection.toggleFollowing()
                    return true
                }
            }
            else -> return true
        }
        // Leave half of the open card's width or height clear, in points.
        session.camera?.let { view ->
            session.camera =
                if (compactHeight) view.copy(x = view.x + 160 / view.zoom) else view.copy(y = view.y + 150 / view.zoom)
        }
        return true
    }

    // Review traffic, when no queue stands out: the worst junction under
    // the congestion layer.
    private suspend fun showWorstDelay(survey: MapPaths): Boolean {
        val worst = townProgress()?.delays?.firstOrNull()
        if (!showCongestion(survey)) return false
        worst?.let { focus(it.x, it.y) }
        return true
    }

    // Pick a tool that a new level opened.
    fun use(tool: NewTool) {
        if (!playBar) return
        when (tool) {
            is NewTool.Road -> StreetTool.roads.firstOrNull { it.index == tool.index }?.let { session.street(it) }
            is NewTool.Layout -> LayoutTool.choices.firstOrNull { it.index == tool.index }?.let { session.chooseLayout(it) }
            NewTool.RaisedRoads -> session.street()
        }
    }

    // Changes to the roads and the queues they made, or null while there
    // is nothing to report.
    suspend fun roadReport(): RoadReport? = readOrNull { it.roadReport() }

    // Open the lanes of a queue in the road report. The roads can change
    // between reading the report and the tap, so read it again. Without its
    // junction, show where it was under the traffic layer.
    suspend fun openQueue(queue: QueuePeak, survey: MapPaths): Boolean {
        val peak = roadReport()?.queues?.firstOrNull { it.kind == queue.kind } ?: return false
        val panel = peak.node?.let { node -> readOrNull { it.junction(node) } }
        if (!guide(NextStep.Locate(peak.x, peak.y), survey)) return false
        if (panel != null) session.junctions(panel, lanes = true) else layers.showLayer(MapLayer.FLOW)
        return true
    }

    // The goals with the map they were read from.
    private class Goals(val map: MapPaths, val town: TownProgress)

    private var goalsRead by mutableStateOf<Goals?>(null)

    // The goals for the level button and the guide on the map. An edit or
    // another town makes a new map, and the goals of the old one go.
    val goals: TownProgress? get() = goalsRead?.takeIf { it.map === session.map }?.town

    suspend fun readGoals() {
        val map = session.map ?: return
        townProgress()?.let { if (session.map === map) goalsRead = Goals(map, it) }
    }

    // Null also when the read failed. The level button, the banners and
    // the goals then wait for the next reading, as when no town is open.
    suspend fun townProgress(): TownProgress? = readOrNull { it.progression() }

    // Read the worst queue for an overview that opens, and only then. An
    // edit during the read drops it, and growth does not.
    suspend fun review(queue: QueueReview) {
        val town = opened
        val revision = session.map?.snapshot?.revision ?: return
        if (queue.read(town)) return
        val advice = readOrNull { it.queueAdvice() }
        if (town == opened && session.map?.snapshot?.revision == revision) queue.set(advice, town, revision)
    }

    // That queue, until the player edits the town or opens another.
    fun current(queue: QueueReview): QueueAdvice? = queue.current(opened, session.map)

    // What the overview shows, all of one moment. A large town takes a few
    // milliseconds for it, so ask once.
    class Overview(val town: TownProgress, val glance: TownGlance, val roads: RoadReport?)

    suspend fun overview(): Overview? = readOrNull { Overview(it.progression(), it.townGlance(), it.roadReport()) }

    // What the next level opens.
    suspend fun nextUnlocks(): List<NewUnlock> = readOrNull { it.nextUnlocks() }.orEmpty()

    suspend fun books(): TownBooks = read(TownBooks::read) ?: throw TownError(TownError.Reason.DAMAGED)

    // The same as `read`, or null also when the read fails.
    private suspend fun <T> readOrNull(question: (Game) -> T): T? = attempt { read(question) }.getOrNull()

    // Read the town for a sheet. The read waits its turn in the queue, as
    // `Session.ask` asks, so it sees the town after the input before it.
    // Null when no town is open or the session has closed. A read that
    // fails throws here, to the sheet, and leaves the town playing: the
    // queue would stop the town and show an error.
    internal suspend fun <T> read(question: (Game) -> T): T? {
        var answer = Result.success<T?>(null)
        session.enqueue { answer = attempt { session.ask(question) } }.join()
        return answer.getOrThrow()
    }

    // What a read answers or throws, but not the end of the session.
    private inline fun <T> attempt(read: () -> T): Result<T> = try {
        Result.success(read())
    } catch (closing: CancellationException) {
        throw closing
    } catch (failure: Exception) {
        Result.failure(failure)
    }

    // Read a sheet once when paused, or once a second during play.
    suspend fun refreshReport(read: suspend () -> Unit) {
        while (currentCoroutineContext().isActive) {
            read()
            if (!session.playing) return
            delay(1.seconds)
        }
    }

    // Whether there is a town whose Free build can be switched. A sandbox
    // always builds free.
    val hasFreeBuild: Boolean get() = !session.sandbox && session.status != null

    // Turn free build on or off for this town. It saves with the town.
    fun setFreeBuild(on: Boolean) {
        if (!hasFreeBuild || session.loading || session.drawing) return
        session.enqueue { session.change { it.setFreeBuild(on); true } }
    }

    // A tile is being unlocked and saved. The map tiles stay open till then.
    var unlocking by mutableStateOf(false)
        private set

    // Spend a tile token on a tile next to the town. Land is permanent, so
    // road Undo and Redo stay where they are.
    fun unlockTile(x: Int, y: Int, survey: MapPaths) {
        if (unlocking) return
        unlocking = true
        session.enqueue {
            var unlocked = false
            try {
                // Ignore a request from a town that has since closed.
                if (session.map !== survey || session.drawing || session.loading) return@enqueue
                session.change { it.unlockTile(x, y, survey.snapshot.revision) }
                unlocked = true
            } finally {
                // After the save that `change` queued. iOS cues once saved.
                session.enqueue {
                    unlocking = false
                    if (unlocked && session.saved) session.cue(Cue.UNLOCK)
                }
            }
        }
    }

    companion object {
        // The steps Android can take. Each one now has its tool or layer.
        fun guides(step: NextStep): Boolean = when (step) {
            NextStep.Road, is NextStep.Place, NextStep.Run, NextStep.Wait, is NextStep.Inspect, is NextStep.Resident,
            is NextStep.Locate, NextStep.Access, NextStep.Logistics -> true
        }
    }
}
