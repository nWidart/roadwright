package com.playroadwright.game.progression

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.available
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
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
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.TownProgress

// How the town is doing beside the tools: the level and its reward, the
// day report, the commute comparison, free build and the land. Ported
// from the parts of the iOS Session that hold them. Make one with the
// session, and use it from the session's thread.
class Progress(val session: Session, val inspection: Inspection) : Session.Watcher {
    // The map layers, which some steps open and the commute banner hides
    // under. Made first, so they read a step before the banners do.
    val layers = MapLayers(session)

    private var shownReward by mutableStateOf<LevelReward?>(null)

    // The reward of the level just reached, until the player closes it. It
    // takes the place of the day report.
    var reward: LevelReward?
        get() = shownReward
        set(value) {
            if (value != shownReward) rewardAnnounced = false
            shownReward = value
            if (value != null) daily = null
        }

    // TalkBack has read the reward. Like a day report, it is read once,
    // so a banner that comes back after a sheet or a tool stays quiet.
    var rewardAnnounced by mutableStateOf(false)
        private set

    fun announced(reward: LevelReward) {
        if (reward == this.reward) rewardAnnounced = true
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
    private class Stepped(val levelUp: Boolean, val reward: LevelReward?, val daily: DailyNotice? = null)

    private var stepped: Stepped? = null

    // Counts the towns opened, so that a read queued for one town never
    // lands on the next.
    private var opened = 0

    override suspend fun stepping(from: Status, to: Status) {
        stepped = null
        val levelUp = to.level > from.level
        val next = if (levelUp) session.ask { it.takeReward() } else reward
        // Rust hands a reward over once. Keep it even when a later read fails.
        stepped = Stepped(levelUp, next)
        val midnight = to.midnight
        val daily = if (midnight != null && next == null) session.ask { DailyNotice(midnight, it.busFinances()) } else null
        stepped = Stepped(levelUp, next, daily)
    }

    override fun shown(previous: Status?, status: Status) {
        val step = stepped
        stepped = null
        if (previous == null) {
            opened += 1
            reward = null
            daily = null
            commutes = CommuteFeedback.Waiting
            return
        }
        if (step != null) {
            if (step.levelUp) {
                reward = step.reward
                session.cue(Cue.UNLOCK)
            }
            step.daily?.let { daily = it }
        }
        if (commutes.needsSample(previous.tick, status.tick)) {
            later { commutes = commutes.receive(session.ask { it.commuteSample() }) }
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

    // The inspector's card is open, or opening.
    private val inspecting: Boolean get() = inspection.inspector.request != null

    // The inspector's card or a letter covers the map.
    private val covered: Boolean get() = inspecting || inspection.letters.reading != null

    // The level of the button at the top, or null while it hides. It
    // shows with the menu open too, but never in a sandbox.
    val visibleLevel: UInt?
        get() = if (playBar && !session.sandbox && missions && !covered && reward == null) session.status?.level else null

    val visibleReward: LevelReward? get() = if (playBar) reward else null

    val visibleDay: DailyNotice? get() = if (playBar && reward == null && !inspecting) daily else null

    val visibleCommutes: CommuteSample?
        get() {
            val sample = (commutes as? CommuteFeedback.Showing)?.sample ?: return null
            return if (playBar && reward == null && daily == null && !covered && layers.shownLayer == null) sample else null
        }

    // Time the day report was on screen while the town played. A cancelled
    // timer may finish after a reward or a town change.
    fun passDay(elapsed: Duration, id: UUID) {
        val notice = daily ?: return
        if (notice.id != id) return
        daily = if (elapsed >= notice.remaining) null else notice.copy(remaining = notice.remaining - elapsed)
    }

    // Show the worst junction of the day, unless the roads changed since.
    fun locateWorst(notice: DailyNotice) {
        val worst = notice.worst ?: return
        if (visibleDay?.id != notice.id || notice.revision != session.map?.snapshot?.revision) return
        focus(worst.x, worst.y)
        daily = null
    }

    // Take the step a goal suggests, on the map the goals were read from.
    // Answers whether it was taken.
    fun guide(step: NextStep, survey: MapPaths): Boolean {
        if (session.loading || survey !== session.map || session.tool != null || !guides(step)) return false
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
        if (session.loading || survey !== session.map || session.tool != null) return false
        layers.showLayer(MapLayer.CONGESTION)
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

    // Read the goals again, since playback can finish a trip or change
    // the worst junction while the sheet is open, and take the step of
    // one of them. A card that opens is moved clear of the map's middle:
    // to the left on a phone on its side, up otherwise.
    suspend fun guide(goal: MissionGoal, level: UInt, survey: MapPaths, compactHeight: Boolean = false): Boolean {
        val town = townProgress() ?: return false
        if (town.level != level) return false
        val step = town.step(goal) ?: return false
        if (!guide(step, survey)) return false
        when (step) {
            is NextStep.Inspect ->
                inspection.inspector = inspection.inspector.copy(expanded = true, people = goal.showPeople)
            is NextStep.Resident -> {
                val request = inspection.inspector.request
                // Wait for the card the step asked for, not for later steps.
                session.enqueue {}.join()
                val status = session.status
                if (inspection.inspector.request != request || status == null) return false
                inspection.focus(inspection.inspector.detail?.position(status, 1f) ?: return false)
                // The first commuter of the river town is followed on the way.
                if (goal == MissionGoal.Challenge && town.level == 1u && town.scenario == "river") {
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

    // Null also when the read failed. The level button, the banners and
    // the goals then wait for the next reading, as when no town is open.
    suspend fun townProgress(): TownProgress? = attempt { read { it.progression() } }.getOrNull()

    // The worst queue in town and what might ease it.
    suspend fun queueAdvice(): QueueAdvice? = attempt { read { it.queueAdvice() } }.getOrNull()

    suspend fun accounts(): Accounts = read { Accounts.read(it) } ?: throw TownError(TownError.Reason.DAMAGED)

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

    // Turn free build on or off for this town. It saves with the town. A
    // sandbox always builds free.
    fun setFreeBuild(on: Boolean) {
        if (session.loading || session.sandbox || session.drawing || session.status == null) return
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
