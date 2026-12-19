package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import java.util.UUID
import kotlin.math.hypot
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.StreetStart
import uniffi.roadwright_native.StreetTarget
import uniffi.roadwright_native.roadCatalogue

// Where the next town comes from.
sealed interface Source {
    // The most recent town, or the starter town on a first launch.
    data object Resume : Source
    data class Open(val id: UUID) : Source
    // A town file the player picked, or one from another device. Whoever
    // reads it must stop at TownStore.LIMIT + 1 bytes: the size is only
    // checked once the bytes are in memory.
    class Import(val data: ByteArray) : Source
    data object Example : Source
    data class New(val start: StartMap, val name: String) : Source
}

// What the screen shows of one town. Use it from one thread only, the one
// `scope` runs on: the main thread in the app. `example` reads the starter
// town that ships with the app. Cancelling `scope` closes the session, and
// what is still queued then never runs. Await `flush` first.
class Session(
    store: TownStore,
    private val scope: CoroutineScope,
    example: () -> ByteArray? = { null },
) {
    var slots by mutableStateOf(emptyList<Slot>())
        private set
    // A new map or status is always a change. Never compare their long lists.
    var map by mutableStateOf<MapPaths?>(null, referentialEqualityPolicy())
        private set
    var status by mutableStateOf<Status?>(null, referentialEqualityPolicy())
        private set
    var camera by mutableStateOf<Camera?>(null)
    var notice by mutableStateOf<String?>(null)
    var error by mutableStateOf<String?>(null)
    // The bytes of the last export, for the screen to hand to a file.
    var document by mutableStateOf<ByteArray?>(null)
    var loading by mutableStateOf(false)
        private set
    var saved by mutableStateOf(true)
        private set
    var speed by mutableStateOf(Playback.Speed.NORMAL)
        private set
    private var running by mutableStateOf(false)

    private var playback = Playback()
    var trafficDeadline: Moment? = null
        private set

    // Keep the player's choice while a tool needs a still map. Leaving
    // the app or pausing during an edit cancels the automatic restart.
    private var wantsPlay = false
    var playing: Boolean
        get() = running
        set(value) {
            wantsPlay = value
            updatePlayback()
        }

    private fun updatePlayback() {
        val run = wantsPlay && !drawing
        if (running == run) return
        running = run
        if (run) playback = Playback(speed = speed) else trafficDeadline = null
    }

    enum class Bar { PLAY, STREET }

    private var shownBar by mutableStateOf(Bar.PLAY)
    var bar: Bar
        get() = shownBar
        private set(value) {
            shownBar = value
            updatePlayback()
        }

    // A tool is open. The clock stops while it is.
    val drawing: Boolean get() = bar != Bar.PLAY

    // The street tool. `start` is the pin the next street grows from.
    var road by mutableStateOf(roads[0])
        private set
    var options by mutableStateOf(RoadOptions())
        private set
    var start by mutableStateOf<Point?>(null)
        private set
    var preview by mutableStateOf<StreetPreview?>(null)
        private set
    var target by mutableStateOf<StreetTarget?>(null)
        private set
    var corner by mutableStateOf<Point?>(null)
        private set
    private var pins = RoadPins()
    private val singleOneWay: Boolean get() = road.oneWay

    val canUndo: Boolean get() = status?.canUndo == true && !loading
    val canRedo: Boolean get() = status?.canRedo == true && !loading

    internal val worker = Worker(store, example)
    // One queued action. `done` ends when the action has run, or when the
    // session closed and it never will.
    private class Queued(val action: suspend () -> Unit) {
        val done = Job()
    }

    private val queue = Channel<Queued>(Channel.UNLIMITED) { it.done.complete() }
    private var last: Job? = null
    private var cameraAtSave: Camera? = null
    internal var cameraSave: Job? = null
        private set

    // A tool notes these when it asks Rust for a preview, and drops the
    // answer if they moved on. `generation` counts every touch, `gesture`
    // every finger that left the map.
    internal var generation = 0
    internal var gesture = 0

    // Runs the queued actions one at a time, for as long as the scope lives.
    private val reader = scope.launch {
        for (item in queue) {
            try {
                item.action()
            } finally {
                item.done.complete()
            }
        }
    }

    init {
        // Nothing runs once the scope is gone. Drop what is queued, so that
        // nobody waits for it for ever.
        reader.invokeOnCompletion { queue.cancel() }
    }

    suspend fun waitForInput() {
        last?.join()
    }

    // Run what is queued and save the town. Await this before cancelling the
    // scope, from the session's thread and without blocking it. Stop play
    // first, or a later step leaves the town ahead of its file. The answer
    // is false when the save failed or the session had already closed.
    suspend fun flush(): Boolean {
        if (!reader.isActive) return false
        save()
        waitForInput()
        return saved && error == null
    }

    // Keep gestures, background saves and file changes in submission order.
    // The job ends when the action has run. In a closed session it ends at
    // once and the action never runs.
    internal fun enqueue(action: suspend () -> Unit): Job {
        val item = Queued {
            try {
                action()
            } catch (failure: Exception) {
                // A session that is closing has nobody left to tell.
                currentCoroutineContext().ensureActive()
                playing = false
                error = failure.message ?: failure.toString()
            }
        }
        last = item.done
        if (queue.trySend(item).isFailure) item.done.complete()
        return item.done
    }

    internal fun display(changed: MapPaths?, frame: Status) {
        if (changed != null) map = changed
        status = frame
    }

    fun load(source: Source) {
        if (loading) return
        loading = true
        stopDrawing()
        playing = false
        enqueue {
            slots = worker.slots()
            if (map != null && !saved) persist()
            val (newMap, newStatus, view) = worker.load(source)
            road = roads[0]
            pins = RoadPins()
            display(newMap, newStatus)
            camera = view
            cameraAtSave = view
            slots = worker.slots()
            saved = true
        }.invokeOnCompletion {
            // Also when the load failed, or the session closed before it ran.
            loading = false
        }
    }

    fun saveCopy(name: String) {
        if (loading || map == null) return
        enqueue { slots = worker.saveCopy(name, camera) }
    }

    fun deleteLocal(slot: Slot) {
        if (loading) return
        enqueue { slots = worker.deleteLocal(slot) }
    }

    fun rename(name: String) {
        if (loading || map == null) return
        enqueue { slots = worker.rename(name) }
    }

    fun export(id: UUID) {
        if (loading) return
        enqueue {
            if (id == slots.firstOrNull()?.id && map != null) persist()
            document = worker.raw(id)
        }
    }

    // Keep the first deadline even during a long series of pans and pinches.
    // Any earlier edit, autosave or explicit save already includes the view.
    fun saveCamera() {
        if (loading || map == null || camera == cameraAtSave || cameraSave != null) return
        if (saved) saved = false
        cameraSave = scope.launch {
            delay(1500.milliseconds)
            val pending = currentCoroutineContext().job
            enqueue {
                if (cameraSave === pending) persist()
            }
        }
    }

    internal suspend fun persist() {
        cameraSave?.cancel()
        cameraSave = null
        val previous = cameraAtSave
        cameraAtSave = camera
        saved = false
        try {
            worker.save(cameraAtSave)
        } catch (failure: Exception) {
            cameraAtSave = previous
            throw failure
        }
        // A gesture may have ended while the worker was writing.
        saved = cameraSave == null
        // A backed-up town gets a new revision with every save.
        if (slots.firstOrNull()?.backup != null) slots = worker.slots()
    }

    fun save() {
        enqueue { persist() }
    }

    fun play(next: Playback.Speed) {
        if (drawing || loading || status == null) return
        if (next != speed) {
            playback.changeSpeed(next)
            speed = next
            if (trafficDeadline != null) trafficDeadline = playback.deadline
        }
        if (!playing) playing = true
    }

    // Step the town while it plays. The screen runs this for as long as
    // `playing` is true. A closed session drops every step, so stop then.
    suspend fun play(wait: Wait = { Playback.wait(it) }) {
        while (playing && reader.isActive && currentCoroutineContext().isActive) {
            if (drawing || loading || status == null) return
            val scheduled = playback.copy()
            val now = try {
                wait(scheduled.deadline)
            } catch (_: Exception) {
                return
            }
            if (!playing || !currentCoroutineContext().isActive) return
            enqueue {
                // Ignore a wake from before a restart or speed change.
                val current = status
                if (!playing || playback != scheduled || current == null) return@enqueue
                val steps = playback.steps(now, current.tick)
                val next = playback.copy()
                if (steps == 0) return@enqueue
                val (frame, changed) = worker.tick(current.buildings, current.level, steps) ?: return@enqueue
                display(changed, frame)
                trafficDeadline = if (playing && playback == next) next.deadline else null
                saved = false
                if (frame.tick % Playback.SAVE_INTERVAL == 0uL) persist()
            }
            waitForInput()
        }
    }

    // Step the town by exactly this many steps, at once and in order with
    // the rest of the queue. Screenshot tests use it for a known tick.
    fun step(steps: Int) {
        require(steps in 1..UShort.MAX_VALUE.toInt()) { "Step 1 to 65535 steps at a time" }
        if (loading) return
        enqueue {
            val current = status ?: return@enqueue
            val (frame, changed) = worker.tick(current.buildings, current.level, steps) ?: return@enqueue
            display(changed, frame)
            saved = false
        }
    }

    fun trafficBlend(at: Moment = Playback.now()): Float = Playback.blend(at, trafficDeadline, speed)

    fun street(choice: RoadChoice = roads[0]) {
        val level = status?.level ?: return
        if (loading || choice.level > level) return
        if (bar == Bar.STREET) cancelTouch() else clearStart()
        road = choice
        bar = Bar.STREET
        enqueue {
            if (worker.ask { it.selectRoad(choice.index, false) } != true) throw EditError()
        }
    }

    // Drop stale motion, never a release. Read the pin inside the queue so
    // quick taps extend the street that the preceding tap actually built.
    fun touch(stroke: Stroke, ended: Boolean) {
        if (!drawing || loading) return
        generation += 1
        if (ended) gesture += 1
        val request = generation
        val contact = gesture
        if (notice != null) notice = null
        enqueue {
            if (!ended && request != generation) return@enqueue
            val point = stroke.point
            // Once Rust has started, show the result until the next one
            // arrives. A fast drag can otherwise starve every preview.
            // Never show it after a release, cancellation or tool change.
            var drawingOptions = options
            var origin = start
            if (origin == null) {
                val direct = stroke.drawsFromOrigin && road.group != 2u
                val aim = if (direct) stroke.origin else point
                val settings = options.settings
                val snap = worker.ask { it.aimStreet(aim.x.toFloat(), aim.y.toFloat(), stroke.reach, settings) }
                if (!ended && contact != gesture) return@enqueue
                if (snap == null || !snap.allowed) {
                    target = if (ended) null else snap
                    if (ended) notice = snap?.note ?: "Choose a starting point"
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
                    notice = null
                    return@enqueue
                } else {
                    target = snap
                    return@enqueue
                }
            }
            // Dragging back cancels. A tap near the pin can still close a
            // gap if it lands on a different road, even after zooming out.
            val near = stroke.near(origin)
            // A snap can move the start sideways. Measure a traced bow
            // against the finger path so that offset never creates a bend.
            val shape = drawingOptions.shape(stroke, start ?: stroke.origin)
            val draft = if (near && (stroke.dragged || point == origin)) {
                null
            } else {
                val distance = hypot(point.x - origin.x, point.y - origin.y).toFloat()
                val reach = if (near) minOf(stroke.reach, distance / 2) else stroke.reach
                val from = StreetStart(origin.x.toFloat(), origin.y.toFloat(), drawingOptions.startLevel)
                val settings = drawingOptions.settings
                worker.ask { it.planStreet(from, point.x.toFloat(), point.y.toFloat(), reach, shape, settings) }
            }
            if (!ended && contact != gesture) return@enqueue
            if (near && (draft?.allowed != true || !draft.snapped)) {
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
                val control = (shape as? StreetShape.Bend)?.let { Point(it.x.toDouble(), it.y.toDouble()) }
                if (corner != control) corner = control
                return@enqueue
            }
            preview = null
            corner = null
            if (draft == null || !draft.allowed || draft.line.size < 4) {
                notice = draft?.summary ?: "Move the endpoint"
                if (start == null) {
                    start = origin
                    options = drawingOptions
                }
                return@enqueue
            }
            val (changed, frame) = worker.edit { it.buildStreet(draft.id) }
            display(changed, frame)
            val end = pins.record(draft, origin, paired = false, continuing = options.continuing)
            start = end.point
            options = options.restore(end, oneWay = singleOneWay)
            notice = null
            persist()
        }
    }

    // Back in the street tool: drop the pin.
    fun backRoad() = clearStart()

    // Drop the previews of a finger that has left the map.
    fun cancelTouch() {
        generation += 1
        gesture += 1
        target = null
        preview = null
        corner = null
        notice = null
        enqueue { worker.ask { it.cancelStreet() } }
    }

    fun clearStart(resetOptions: Boolean = false) {
        cancelTouch()
        enqueue {
            start = null
            options = if (resetOptions) RoadOptions() else options.stop()
            notice = null
        }
    }

    fun stopDrawing() {
        bar = Bar.PLAY
        clearStart(resetOptions = true)
    }

    fun undo() = replay(redo = false)

    fun redo() = replay(redo = true)

    private fun replay(redo: Boolean) {
        if (!(if (redo) canRedo else canUndo)) return
        playing = false
        cancelTouch()
        val resume = bar == Bar.STREET
        enqueue {
            val current = status ?: return@enqueue
            if (!(if (redo) current.canRedo else current.canUndo)) return@enqueue
            val (changed, frame) = worker.replay(redo)
            display(changed, frame)
            val pin = pins.replay(redo, paired = false)
            start = if (resume) pin?.point else null
            options = if (resume && pin != null) options.restore(pin, oneWay = singleOneWay) else options.stop()
            notice = null
            persist()
        }
    }

    companion object {
        val roads: List<RoadChoice> by lazy { roadCatalogue() }
    }
}
