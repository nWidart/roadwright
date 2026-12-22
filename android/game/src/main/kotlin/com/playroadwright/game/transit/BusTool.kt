package com.playroadwright.game.transit

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import kotlinx.coroutines.CancellationException
import uniffi.roadwright_native.Status

// The bus tool, opened by Transport on the play bar. It lets the town
// play and the map move until the player draws a line or places a stop.
// Then one finger taps stops onto streets, with the magnifier while it
// holds or slides, and the clock stops. Ported from the bus parts of the
// iOS session.
class BusTool(private val session: Session) : Tool {
    private var state by mutableStateOf(Transit())

    // What the tool shows. Change it through the tool, never directly.
    var transit: Transit
        get() = state
        private set(value) {
            val was = state.editing
            state = value
            if (value.draft == null) discarding = false
            if (was != value.editing) session.toolChanged()
        }

    // A request is on its way through the queue. Undo, Redo and the bar
    // wait for it.
    override var busy by mutableStateOf(false)
        private set

    // Back asked to throw the draft away. The bar asks the player first.
    // It ends with the draft.
    var discarding by mutableStateOf(false)

    // Undo, Back or Discard asked for the manager while a request was
    // busy. It opens when that request ends, and Back waits for it.
    private var reopen = false

    override val draws: Boolean get() = transit.editing
    override val showsDirections: Boolean get() = false

    private fun update(change: Transit.() -> Unit) {
        transit = transit.copy().apply(change)
    }

    // Ask Rust and show the answer, in order with everything else. Every
    // request goes through `session.change`, because a tap may place a
    // stop. One that changes nothing leaves the town unshown and unsaved.
    // What the player changed while Rust answered stays: the page, the view
    // of the lines and the draft. Only Open waits for a busy request: the
    // others follow a tap that the player can make again.
    fun request(request: Transit.Request) {
        if (session.loading || session.tool !== this) return
        if (busy) {
            if (request == Transit.Request.Open) reopen = true
            return
        }
        if (request == Transit.Request.Open || request == Transit.Request.Performance) {
            val was = transit
            transit = Transit().apply {
                solo = was.solo
                order = was.order
            }
        }
        busy = true
        session.enqueue {
            // A draft that stays open needs its plan again.
            var more = false
            try {
                if (session.tool !== this) return@enqueue
                val before = transit
                val next = before.copy()
                var changed = false
                try {
                    session.change { game -> next.apply(request, game).also { changed = it } }
                } catch (_: EditError) {
                    // The town did not change: a page, a preview, a tap or a
                    // refused edit.
                }
                more = next.keep(before, transit)
                if (session.tool === this) transit = next
                session.cue(if (next.problem != null) Cue.REFUSED else if (changed) Cue.PLACE else Cue.CHOOSE)
            } finally {
                busy = false
                if (reopen) {
                    reopen = false
                    this.request(Transit.Request.Open)
                } else if (more) {
                    this.request(Transit.Request.Preview)
                }
                route()
            }
        }
    }

    // Read the paths that the map still misses, one at a time. The town steps
    // and the player goes on between them, and no more follow once the tool
    // closes.
    private var routing = false

    private fun route() {
        if (routing || session.tool !== this || transit.unrouted == null) return
        routing = true
        session.enqueueAside {
            try {
                val id = transit.unrouted
                if (session.tool !== this || id == null) return@enqueueAside
                val path = session.ask { Transit.path(id, it) } ?: return@enqueueAside
                // The list may have opened again since, with new lines.
                if (transit.line(id) != null) update { paths = paths + (id to path) }
            } finally {
                routing = false
            }
            route()
        }
    }

    // Draw a new line, change the stops of `line`, or start one at `stop`.
    fun startLine(line: BusLine? = null, from: BusStop? = null) = draw(BusDraft(line), from)

    // Draw a new line with the stops and the service of `line`.
    fun copyLine(line: BusLine) = draw(BusDraft(line).copied())

    private fun draw(next: BusDraft, from: BusStop? = null) {
        if (busy) return
        update {
            page = null
            placing = false
            plan = null
            notes = null
            schedule = null
            draft = from?.let { next.added(it.pos) } ?: next
        }
        request(Transit.Request.Preview)
    }

    // Review the draft, or change the fleet and schedule of a line.
    fun review() = update { page = Transit.Page.Service }

    // Show the map again. The manager closes.
    fun closePage() = update { page = null }

    // The next tap places a stop that belongs to no line yet.
    fun placeStop() = update {
        placing = true
        page = null
    }

    // The next tap puts a stop at `index` of the draft.
    fun insert(index: Int) = update {
        draft = draft?.copy(insertAt = index)
        page = null
    }

    // Change the draft's name, colour or service. Its stops change with the
    // edits below, which plan the route again.
    fun schedule(next: BusDraft) {
        val before = transit.draft ?: return
        update { draft = next }
        if (!next.runsAs(before)) study()
    }

    // The words beside the draft follow each change. Quick presses on a
    // stepper share one answer.
    private var studying = false

    private fun study() {
        if (studying) return
        studying = true
        session.enqueue {
            studying = false
            if (session.tool !== this || transit.draft == null) return@enqueue
            val next = transit.copy()
            session.ask { next.study(it) }
            if (session.tool !== this || transit.draft == null) return@enqueue
            update {
                notes = next.notes
                schedule = next.schedule
            }
        }
    }

    // Sort the line list by `column`.
    fun sort(column: BusColumn) = update { order = order.by(column) }

    // Show only the chosen line on the map, or all of them again.
    fun showAlone(alone: Boolean) = update { solo = alone }

    fun removeStop(index: Int) = editStops { it.removed(index) }

    fun undoStop() = editStops { it.undone() }

    fun redoStop() = editStops { it.redone() }

    private fun editStops(edit: (BusDraft) -> BusDraft) {
        if (busy) return
        update { draft = draft?.let(edit) }
        request(Transit.Request.Preview)
    }

    override fun touch(stroke: Stroke, ended: Boolean) {
        if (ended) request(Transit.Request.Tap(stroke))
    }

    override fun tap(stroke: Stroke) = request(Transit.Request.Tap(stroke))

    override fun cancelTouch() {}

    // The player chose to throw the draft away. The dialog closes at once,
    // even while a request is busy and the draft waits for it.
    fun discard() {
        discarding = false
        request(Transit.Request.Open)
    }

    // Back first offers to discard the draft, then stops placing, then
    // closes the tool.
    override fun back(): Boolean {
        if (reopen) return true
        if (transit.draft != null) {
            discarding = true
            return true
        }
        if (!transit.placing) return false
        request(Transit.Request.Open)
        return true
    }

    override val canGoBack: Boolean get() = transit.editing

    override val hint: Hint
        get() {
            val state = transit
            (state.problem ?: state.plan?.problem)?.let { return Hint(it) }
            if (state.placing) return Hint("Tap a street to place a stop")
            state.draft?.let { draft ->
                draft.insertAt?.let { return Hint("Tap to insert stop ${it + 1}") }
                if (draft.stops.isEmpty()) return Hint("Tap a stop or a street near homes")
                if (draft.stops.size < 2) {
                    val nearby = state.notes?.stops?.singleOrNull()?.let { "$it\n" }.orEmpty()
                    return Hint(nearby + "Tap another stop or a street near jobs")
                }
                state.notes?.let { return Hint("${it.reach} · ${it.coverage}") }
            }
            return Hint(state.focus?.let { state.line(it)?.name } ?: "Tap a stop for arrivals, or a line")
        }

    // Undo and Redo changed the roads. Lines may have new routes, so start
    // again from the manager.
    override fun replayed(redo: Boolean, note: Any?) = request(Transit.Request.Open)

    // Keep the open page up to date while the town plays, about twice a
    // second at every speed. The words of a line plan its route again, so
    // its page follows once a second, as on the web.
    override suspend fun stepping(from: Status, to: Status) {
        val page = transit.page ?: return
        val pace = (if (page is Transit.Page.Line) 10u else 5u) * session.speed.rate.toUInt()
        if (from.tick / pace == to.tick / pace) return
        val live = transit.copy()
        try {
            session.ask { live.apply(Transit.Request.Inspect(page), it) }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The page waits for the next steps. The town plays on.
            return
        }
        if (session.tool !== this || transit.page != live.page) return
        val shown = transit
        if (live.about == shown.about && live.move == shown.move && live.report == shown.report && live.board == shown.board &&
            live.stations == shown.stations && live.lines == shown.lines && live.budget == shown.budget) return
        update {
            about = live.about
            move = live.move
            report = live.report
            board = live.board
            stations = live.stations
            lines = live.lines
            budget = live.budget
        }
    }
}

// Open the bus tool on its manager or on how its lines did, or ask the open
// one. Opening again starts afresh, as on iOS.
fun Session.buses(request: Transit.Request = Transit.Request.Open) {
    if (loading) return
    val open = tool as? BusTool
    if (request != Transit.Request.Open && request != Transit.Request.Performance) {
        open?.request(request)
        return
    }
    (open ?: BusTool(this).also(::open)).request(request)
}
