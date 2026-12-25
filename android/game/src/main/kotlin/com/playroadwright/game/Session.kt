package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import com.playroadwright.game.buildings.BuildingDeck
import com.playroadwright.game.cloud.CloudSaves
import com.playroadwright.game.cloud.TownUpload
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.land.LandScouting
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Moment
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.playback.Wait
import com.playroadwright.game.progression.StreetSketch
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Slot
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.TownFacts
import com.playroadwright.game.towns.TownStore
import java.util.UUID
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
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

// Where the next town comes from.
sealed interface Source {
    // The most recent town, or the starter town on a first launch.
    data object Resume : Source
    data class Open(val id: UUID) : Source
    // A town file the player picked, or one from another device. Read it
    // with readTownFile, which stops at TownStore.IMPORT_LIMIT: the size
    // is only checked here once the bytes are in memory.
    class Import(val data: ByteArray) : Source
    // A cloud backup, downloaded. It opens as a new town that backs up
    // nowhere, and starts to play.
    class Restore(val data: ByteArray) : Source
    data object Example : Source
    data class New(val start: StartMap, val name: String) : Source
    // A copy of the open town, named Unlimited buildings, whose deck no
    // longer limits the buildings. The original keeps its deck.
    data object Unlimited : Source
    // A copy of the open town with every tool, saved as a town of its own.
    data class AllTools(val name: String, val freeBuild: Boolean) : Source
    // The map of the open town as it started, with every tool, kept only
    // in memory. The open town is saved first and comes back on exit.
    data object Sandbox : Source
    data object ExitSandbox : Source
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
    // Where the map on the screen looks. It fits the town itself while
    // `camera` is null, so the map sets this as it draws.
    var shown: Camera? = null
    // What the player sees. Null before the map has shown.
    val viewed: Camera? get() = camera ?: shown
    var notice by mutableStateOf<String?>(null)
    var error by mutableStateOf<String?>(null)
    // The bytes of the last export, for the screen to hand to a file.
    var document by mutableStateOf<ByteArray?>(null)
    var loading by mutableStateOf(false)
        private set
    // True once the town on screen is on the disk.
    var saved: Boolean
        get() = savedState
        private set(value) {
            savedState = value
            changes += 1
        }
    private var savedState by mutableStateOf(true)
    // Counts the saves that reached the disk. While the town plays, `saved`
    // may stay false through all of them.
    var saves by mutableIntStateOf(0)
        private set
    // Counts every change of `saved`, so an autosave that lands late can
    // tell whether the town moved on since it was read.
    private var changes = 0
    var speed by mutableStateOf(Playback.Speed.NORMAL)
        private set
    // A sandbox is open. Nothing is saved, copied or exported until the
    // player leaves it.
    var sandbox by mutableStateOf(false)
        private set
    private var running by mutableStateOf(false)
    // Cloud backups, when the app has them. New towns back up to the
    // signed-in account, and saves send them on.
    var cloud: CloudSaves? = null
    // The app shows on screen. A restore that ends while it is away opens
    // the town paused, as iOS does.
    var sceneActive = true

    private var playback = Playback()
    var trafficDeadline: Moment? = null
        private set

    // Keep the player's choice while a tool or a window needs a still map. Leaving
    // the app or pausing during an edit cancels the automatic restart.
    private var wantsPlay = false
    var playing: Boolean
        get() = running
        set(value) {
            wantsPlay = value
            updatePlayback()
        }

    // What the session reports to sound and touch feedback. Nothing
    // listens yet.
    var cue: (Cue) -> Unit = {}

    // Something beside the tools that keeps up with the town, such as the
    // inspector. The session calls it on its own thread.
    interface Watcher {
        // The town took steps. This runs in the queue before the new
        // status shows, so a card can ask Rust about the same step. Keep
        // what it reads until `shown`: state set here would show beside the
        // old status. A failure here still lets the step show.
        suspend fun stepping(from: Status, to: Status) {}

        // A new status shows, after a step, an edit or a load. `previous`
        // is null for the first status of a town, and only then: a step
        // that was under way when a load began still has the status
        // before it, as the load may fail and leave its town open.
        fun shown(previous: Status?, status: Status) {}

        // A new status is about to show, with `map`. This runs in the
        // queue after `stepping`, so a watcher can read Rust for what
        // draws over that map. Keep what it reads until `shown`.
        // `previous` is as in `shown`. A failure here shows as the error,
        // and the status still shows and the action still finishes.
        suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {}

        // The player turned to something else: a tool, another town, Undo
        // or Redo.
        fun interrupted() {}

        // The open tool closed, with Done, Back or a load. This runs in the
        // queue, after what the tool asked of the town, so another tool may
        // be open by then.
        fun closed() {}
    }

    // Each new watcher makes a new list. A tool adds its memory when it first
    // opens, which can be while `show` waits for a watcher to read.
    private var watchers = emptyList<Watcher>()

    fun watch(watcher: Watcher) {
        watchers += watcher
    }

    // The building deck of the open town, which everyone reads. It watches
    // first, so after a step every other watcher sees the deck of the
    // status shown. After a load, an edit, Undo or Redo, the deck is read
    // later in the queue, so for a moment it is the deck from before.
    val deck = BuildingDeck(this)

    // The first street that a made-up town sketches on its map.
    val streetSketch = StreetSketch(this)

    // The tiles that a made-up town scouts, and the site it shows.
    val land = LandScouting(this)

    // A window covers the game, as that of a new level does. The clock waits
    // while it shows, whatever the player chose, and then goes on as before.
    var covered = false
        set(value) {
            field = value
            updatePlayback()
        }

    private fun updatePlayback() {
        val run = wantsPlay && !covered && tool?.stopsClock != true
        if (running == run) return
        running = run
        if (run) playback = Playback(speed = speed) else trafficDeadline = null
    }

    // The open tool, or null while the town plays. Tools.kt in the app
    // lists them.
    private var openTool by mutableStateOf<Tool?>(null)
    var tool: Tool?
        get() = openTool
        private set(value) {
            openTool = value
            updatePlayback()
            if (value != null) watchers.forEach { it.interrupted() }
            if (drawing && !loading) cue(Cue.CHOOSE)
        }

    // A tool is open and one finger on the map draws with it.
    val drawing: Boolean get() = tool?.draws == true

    // The open tool changed `draws` or `stopsClock`.
    fun toolChanged() = updatePlayback()

    // One entry for each edit in Rust's Undo history, so Undo and Redo can
    // hand a tool back what it noted about an edit, such as where a street
    // began. Most edits note nothing. An edit Rust cannot undo, such as a
    // bus stop, has no entry.
    private class Edit(val kind: Class<out Tool>?, val note: Any?)
    private val done = mutableListOf<Edit>()
    private val undone = mutableListOf<Edit>()
    // The town left for a sandbox keeps its Rust history, so its entries
    // wait here until the player comes back.
    private var aside: Pair<List<Edit>, List<Edit>>? = null

    // A busy tool holds Undo and Redo, so the buttons show them off.
    val canUndo: Boolean get() = status?.canUndo == true && !loading && tool?.busy != true
    val canRedo: Boolean get() = status?.canRedo == true && !loading && tool?.busy != true

    private val worker = Worker(store, example)
    // Tests hold autosave writes here. See Worker.autosaveWrite.
    internal var autosaveWrite by worker::autosaveWrite
    // One queued action. `done` ends when the action has run, or when the
    // session closed and it never will.
    private class Queued(val action: suspend () -> Unit) {
        val done = Job()
    }

    private val queue = Channel<Queued>(Channel.UNLIMITED) { it.done.complete() }
    private var last: Job? = null
    // The last action that only fills in what the screen shows.
    private var lastAside: Job? = null
    private var cameraAtSave: Camera? = null
    // The last autosave, until its file is written and the session has
    // taken note.
    private var autosaving: Job? = null
    // Each save takes the next number as it starts. The worker keeps the
    // number of the newest one on the disk, so a failed autosave that
    // reports late can tell whether any newer save has replaced it.
    private var savesTaken = 0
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

    // Also waits for what the queued actions queue in turn, such as the
    // save after an edit, and for the autosaves they started to reach the
    // disk. While the town plays, the queue keeps filling, so this can
    // wait for a step or two more, but not for a later autosave.
    suspend fun waitForInput() {
        waitForQueue()
        // The last autosave waits for every one before it, then notes in
        // the queue that it landed.
        autosaving?.join()
        waitForQueue()
    }

    // The same, but an autosave may still be writing. The play loop waits
    // only for this, so a step never waits for the disk. Public, as the app
    // builds the step benchmark, which uses it, in a module of its own.
    suspend fun waitForQueue() {
        while (true) {
            val job = last ?: return
            job.join()
            if (last === job) return
        }
    }

    // Also waits for what `enqueueAside` queued, until the screen shows all it
    // is going to. The tests wait for this.
    suspend fun waitForScreen() {
        waitForInput()
        while (true) {
            val job = lastAside ?: return
            job.join()
            if (lastAside === job) return
        }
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
        val item = queued(action)
        last = item.done
        return send(item)
    }

    // The same, for slow work that only fills in what the screen shows, such
    // as the path of a bus line. It takes its turn in the queue, but neither
    // the play loop nor `flush` waits for it, so it may queue more of its
    // kind from inside. Keep each one short: a step waits while one runs.
    internal fun enqueueAside(action: suspend () -> Unit): Job {
        val item = queued(action)
        lastAside = item.done
        return send(item)
    }

    private fun queued(action: suspend () -> Unit) = Queued {
        try {
            action()
        } catch (failure: Exception) {
            // A session that is closing has nobody left to tell.
            currentCoroutineContext().ensureActive()
            playing = false
            cue(Cue.REFUSED)
            error = failure.message ?: failure.toString()
        }
    }

    private fun send(item: Queued): Job {
        if (queue.trySend(item).isFailure) item.done.complete()
        return item.done
    }

    // Show a new status, and a new map with it, once the watchers have read
    // what goes with them. `opened` is as in `display`.
    private suspend fun show(changed: MapPaths?, frame: Status, opened: Boolean = false) {
        val previous = if (opened) null else status
        for (watcher in watchers) {
            try {
                watcher.showing(previous, frame, changed ?: map)
            } catch (failure: Exception) {
                currentCoroutineContext().ensureActive()
                error = failure.message ?: failure.toString()
            }
        }
        display(changed, frame, opened)
    }

    // `opened` is true for the first status of a town.
    internal fun display(changed: MapPaths?, frame: Status, opened: Boolean = false) {
        if (changed != null) map = changed
        val previous = if (opened) null else status
        status = frame
        watchers.forEach { it.shown(previous, frame) }
    }

    fun load(source: Source) {
        if (loading) return
        // Any town to open, such as a file sent from another app, waits
        // until the player leaves the sandbox. Tell them so.
        if (sandbox && source != Source.ExitSandbox) {
            error = EXIT_SANDBOX_FIRST
            return
        }
        if (!sandbox && source == Source.ExitSandbox) return
        loading = true
        val owner = cloud?.user?.id
        watchers.forEach { it.interrupted() }
        stopDrawing()
        playing = false
        enqueue {
            // Enter only after saving the current view and every edit.
            // Leaving needs no disk access.
            if (source == Source.Sandbox) {
                persist()
            } else if (!sandbox) {
                slots = worker.slots()
                if (map != null && !saved) persist()
            }
            val (newMap, newStatus, view) = worker.load(source, owner)
            // Rust keeps no history across a load, except for the town
            // that a sandbox hands back.
            val back = if (source == Source.ExitSandbox) aside else null
            aside = if (source == Source.Sandbox) done.toList() to undone.toList() else null
            done.clear()
            undone.clear()
            back?.let { (old, redone) -> done += old; undone += redone }
            show(newMap, newStatus, opened = true)
            camera = view
            cameraAtSave = view
            when (source) {
                Source.Sandbox -> sandbox = true
                Source.ExitSandbox -> sandbox = false
                else -> slots = worker.slots()
            }
            saved = !sandbox
            if (source is Source.Restore && sceneActive) {
                loading = false
                play(Playback.Speed.NORMAL)
            }
            cloud?.sync(this)
        }.invokeOnCompletion {
            // Also when the load failed, or the session closed before it ran.
            loading = false
        }
    }

    fun saveCopy(name: String) {
        if (loading || sandbox || map == null) return
        val owner = cloud?.user?.id
        enqueue {
            slots = worker.saveCopy(name, camera, owner)
            cloud?.sync(this)
        }
    }

    fun deleteLocal(slot: Slot) {
        if (loading || sandbox) return
        enqueue { slots = worker.deleteLocal(slot) }
    }

    fun rename(name: String) {
        if (loading || sandbox || map == null) return
        enqueue {
            slots = worker.rename(name)
            cloud?.sync(this)
        }
    }

    // Start or stop backing up a town to the signed-in account.
    fun setBackup(id: UUID, enabled: Boolean) {
        val owner = cloud?.user?.id
        if (sandbox || loading || owner == null) return
        enqueue {
            if (cloud?.user?.id != owner) return@enqueue
            if (enabled && id == slots.firstOrNull()?.id && !saved) persist()
            slots = worker.setBackup(id, owner, enabled)
            if (enabled) cloud?.sync(this)
        }
    }

    // The server holds this revision of the town.
    fun confirm(slot: Slot) {
        enqueue { slots = worker.confirm(slot) }
    }

    // The revision of a town to upload, or null when it no longer waits.
    suspend fun upload(slot: Slot, owner: UUID, build: String): TownUpload? = worker.upload(slot, owner, build)

    // The people and the size of a saved town, for the list of towns.
    suspend fun facts(slot: Slot): TownFacts? = worker.facts(slot)

    // The size alone, which costs no reading.
    suspend fun size(slot: Slot): Long? = worker.size(slot)

    // The map of a saved town and where the player left it, for its picture.
    suspend fun look(slot: Slot): Pair<MapPaths, Camera?>? = worker.look(slot)

    fun export(id: UUID) {
        if (loading || sandbox) return
        enqueue {
            if (id == slots.firstOrNull()?.id && map != null) persist()
            document = worker.raw(id)
        }
    }

    // Show the whole town again, as a new town opens, and save that view.
    fun fitTown() {
        camera = null
        save()
    }

    // Keep the first deadline even during a long series of pans and pinches.
    // Any earlier edit, autosave or explicit save already includes the view.
    fun saveCamera() {
        if (loading || sandbox || map == null || camera == cameraAtSave || cameraSave != null) return
        if (saved) saved = false
        cameraSave = scope.launch {
            delay(1500.milliseconds)
            val pending = currentCoroutineContext().job
            enqueue {
                if (cameraSave === pending) persist()
            }
        }
    }

    // How a save began: its number, the view it took, the view of the save
    // before it, and `changes` once it turned `saved` false.
    private class Begun(val number: Int, val taken: Camera?, val previous: Camera?, val mark: Int)

    // Begin a save of the town and its view, unless a sandbox is open:
    // `saved` turns false and the save takes the next number. `write` hands
    // the view and the number to the worker. If it fails, the view of the
    // last save is back, so a later view save writes it again.
    private suspend fun <T> begin(write: suspend (Camera?, Int) -> T): Pair<Begun, T>? {
        if (sandbox) return null
        cameraSave?.cancel()
        cameraSave = null
        val previous = cameraAtSave
        val taken = camera
        cameraAtSave = taken
        saved = false
        val begun = Begun(++savesTaken, taken, previous, changes)
        val result = try {
            write(taken, begun.number)
        } catch (failure: Exception) {
            cameraAtSave = previous
            throw failure
        }
        return begun to result
    }

    internal suspend fun persist() {
        begin { view, number -> worker.save(view, number) } ?: return
        saves += 1
        // A gesture may have ended while the worker was writing.
        saved = cameraSave == null
        revised()
    }

    // A backed-up town gets a new revision with every save.
    private suspend fun revised() {
        if (slots.firstOrNull()?.backup != null) {
            slots = worker.slots()
            cloud?.schedule(this)
        }
    }

    // Save as `persist` does while the town plays, but leave the file to be
    // written on another thread, so the next step need not wait. Files still
    // change in the order the session asked. `saved` turns true, and a
    // backed-up town shows its new revision, only once the bytes are on the
    // disk and only if nothing changed since. A failed write shows as the
    // error, as with `persist`, unless a newer save is on the disk by then.
    private suspend fun autosave() {
        val people = status?.people ?: return
        val (begun, write) = begin { view, number -> worker.autosave(view, people, number) } ?: return
        val earlier = autosaving
        autosaving = scope.launch {
            val failure = write?.await()
            earlier?.join()
            enqueue {
                // A newer save wrote the town, perhaps another town, since.
                if (worker.written > begun.number) return@enqueue
                if (failure != null) {
                    if (cameraAtSave == begun.taken) cameraAtSave = begun.previous
                    throw failure
                }
                saves += 1
                if (changes == begun.mark) saved = cameraSave == null
                revised()
            }.join()
        }
    }

    fun save() {
        enqueue {
            if (sandbox) return@enqueue
            persist()
            cloud?.sync(this)
        }
    }

    // The open tool keeps the town still.
    private val stopped: Boolean get() = tool?.stopsClock == true

    fun play(next: Playback.Speed) {
        if (stopped || loading || status == null) return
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
            if (stopped || loading || status == null) return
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
                stepped(current, frame, changed)
                trafficDeadline = if (playing && playback == next) next.deadline else null
                if (frame.tick % Playback.SAVE_INTERVAL == 0uL) autosave()
            }
            waitForQueue()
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
            stepped(current, frame, changed)
        }
    }

    // Show steps that Rust has taken, even when a watcher fails on them.
    private suspend fun stepped(current: Status, frame: Status, changed: MapPaths?) {
        try {
            watchers.forEach { it.stepping(current, frame) }
            tool?.stepping(current, frame)
        } finally {
            show(changed, frame)
            saved = false
        }
    }

    fun trafficBlend(at: Moment = Playback.now()): Float = Playback.blend(at, trafficDeadline, speed)

    // Open a tool, closing the one that was open.
    fun open(next: Tool) {
        if (loading) return
        if (tool != null) cancelTouch()
        notice = null
        tool = next
    }

    // Close the open tool. The clock goes on if it was going before.
    fun stopDrawing() {
        if (tool == null) return
        cancelTouch()
        tool = null
        enqueue { watchers.forEach { it.closed() } }
    }

    // System Back: the tool goes one step back, or closes. False when no
    // tool is open, so Back is the app's.
    fun back(): Boolean {
        val open = tool ?: return false
        if (!open.back()) stopDrawing()
        return true
    }

    // A finger on the map while a tool is open. Count it, so the tool can
    // drop what Rust answers too late.
    fun touch(stroke: Stroke, ended: Boolean) {
        val open = tool ?: return
        if (loading) return
        generation += 1
        if (ended) gesture += 1
        if (notice != null) notice = null
        open.touch(stroke, ended)
    }

    // A tap on the map while the open tool does not draw, such as the iOS
    // bus tool choosing a stop.
    fun tap(stroke: Stroke) {
        val open = tool ?: return
        if (loading || open.draws) return
        if (notice != null) notice = null
        open.tap(stroke)
    }

    // Drop the previews of a finger that has left the map.
    fun cancelTouch() = cancelTouch(navigating = false)

    // The same, where `navigating` says a second finger landed to move the
    // map. A lift over a bar, Back or a new tool is not navigating.
    fun cancelTouch(navigating: Boolean) {
        generation += 1
        gesture += 1
        notice = null
        tool?.cancelTouch(navigating)
    }

    // Ask the town something, such as where a street would go. Call it in
    // the queue. Null when no town is open. It may change what Rust holds
    // for a preview or a selection, as `selectRoad` and `cancelStreet` do,
    // but never the town: change that with `commit` or `change`.
    internal suspend fun <T> ask(question: (Game) -> T): T? = worker.ask(question)

    // Change the town with an edit that Rust's Undo can take back, such as
    // a street. Call it in the queue. `change` makes the edit and answers
    // whether it took. The new town shows, and `note` comes back to the
    // open tool on Undo or Redo. The town is saved after the action that
    // called this, so the tool can move its pin first. When `change`
    // answers false nothing changes, and the queue reports that the town
    // changed. A tool passes itself as `by`: it may have closed before
    // the queue got here.
    internal suspend fun commit(note: Any? = null, by: Tool? = tool, change: (Game) -> Boolean) =
        write(change, Edit(by?.javaClass, note))

    // Change the town with an edit that Rust's Undo cannot take back, such
    // as a bus stop. It shows and is saved as with `commit`, and Undo and
    // Redo go on as before it.
    internal suspend fun change(change: (Game) -> Boolean) = write(change, null)

    // One part of an edit that the player is still making, such as a row of
    // buildings under a finger. It shows at once. The last part, with
    // `ends`, makes the entry in Rust's Undo history and is saved. Answers
    // false when the part changed nothing. Call it in the queue.
    internal suspend fun extend(ends: Boolean = false, by: Tool? = tool, change: (Game) -> Boolean): Boolean {
        if (ask(change) != true) return false
        if (ends) {
            commit(by = by) { true }
        } else {
            val (changed, frame) = worker.edit { true }
            show(changed, frame)
            saved = false
        }
        return true
    }

    private suspend fun write(change: (Game) -> Boolean, edit: Edit?) {
        val before = status
        val (changed, frame) = worker.edit(change)
        show(changed, frame)
        saved = false
        // Trust what Rust shows over what the tool said.
        if (entered(before, frame) ?: (edit != null)) {
            done += edit ?: Edit(null, null)
            undone.clear()
        }
        enqueue { persist() }
    }

    // Whether an edit made an entry in Rust's Undo history, when the status
    // can tell. A new entry turns Undo on and clears what Redo would bring
    // back. When Undo was on and Redo off before, the status cannot tell.
    private fun entered(before: Status?, after: Status): Boolean? = when {
        before == null -> null
        before.canRedo -> !after.canRedo
        !before.canUndo -> after.canUndo
        else -> null
    }

    // The notes of the edits Undo can take back, the latest last.
    internal val notes: List<Any?> get() = done.map { it.note }

    fun undo() = replay(redo = false)

    // The same, but only if `wanted` still holds when the edits before it
    // are done.
    internal fun undo(wanted: () -> Boolean) = replay(redo = false, wanted)

    fun redo() = replay(redo = true)

    private fun replay(redo: Boolean, wanted: () -> Boolean = { true }) {
        if (!(if (redo) canRedo else canUndo)) return
        if (tool?.replayStopsClock != false) playing = false
        watchers.forEach { it.interrupted() }
        cancelTouch()
        val open = tool
        enqueue {
            val current = status ?: return@enqueue
            if (!(if (redo) current.canRedo else current.canUndo) || !wanted()) return@enqueue
            val (changed, frame) = worker.replay(redo)
            show(changed, frame)
            cue(Cue.UNDO)
            // An edit from before this session has no entry.
            val (from, to) = if (redo) undone to done else done to undone
            val edit = if (from.isEmpty()) null else from.removeAt(from.lastIndex).also { to += it }
            // Only the kind of tool that made the edit gets its note. Any
            // other hears that the town changed, as an iOS tool does.
            val note = edit?.takeIf { it.kind == open?.javaClass }?.note
            if (open != null && open === tool) open.replayed(redo, note)
            notice = null
            persist()
        }
        open?.replaying(redo)
    }

    companion object {
        // What a player hears who opens a town while a sandbox is open.
        const val EXIT_SANDBOX_FIRST = "Exit the sandbox to open a town."
    }
}
