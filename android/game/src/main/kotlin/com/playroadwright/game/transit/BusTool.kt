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

    private fun update(change: Transit.() -> Unit) {
        transit = transit.copy().apply(change)
    }

    // Ask Rust and show the answer, in order with everything else. Every
    // request goes through `session.change`, because a tap may place a
    // stop. One that changes nothing leaves the town unshown and unsaved.
    // A page the player opened or closed while Rust answered stays as they
    // left it. Only Open waits for a busy request: the others follow a tap
    // that the player can make again.
    fun request(request: Transit.Request) {
        if (session.loading || session.tool !== this) return
        if (busy) {
            if (request == Transit.Request.Open) reopen = true
            return
        }
        if (request == Transit.Request.Open) transit = Transit()
        busy = true
        session.enqueue {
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
                if (transit.page != before.page) next.page = transit.page
                if (session.tool === this) transit = next
                session.cue(if (next.problem != null) Cue.REFUSED else if (changed) Cue.PLACE else Cue.CHOOSE)
            } finally {
                busy = false
                if (reopen) {
                    reopen = false
                    this.request(Transit.Request.Open)
                }
            }
        }
    }

    // Draw a new line, change the stops of `line`, or start one at `stop`.
    fun startLine(line: BusLine? = null, from: BusStop? = null) {
        if (busy) return
        update {
            page = null
            placing = false
            plan = null
            draft = BusDraft(line).let { draft -> from?.let { draft.added(it.pos) } ?: draft }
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

    // Change the draft's service: fleet, periods and gap. Its stops change
    // with the edits below, which plan the route again.
    fun schedule(next: BusDraft) {
        if (transit.draft != null) update { draft = next }
    }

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
                if (draft.stops.size < 2) {
                    return Hint(if (draft.stops.isEmpty()) "Tap a street or a stop to begin" else "Tap another street or stop")
                }
                state.plan?.let { return Hint("${it.demand} direct · ${it.connections} with a change") }
            }
            return Hint(state.focus?.let { state.line(it)?.name } ?: "Tap a stop for arrivals")
        }

    // Undo and Redo changed the roads. Lines may have new routes, so start
    // again from the manager.
    override fun replayed(redo: Boolean, note: Any?) = request(Transit.Request.Open)

    // Keep the open page up to date while the town plays, every ten steps.
    override suspend fun stepping(from: Status, to: Status) {
        val page = transit.page ?: return
        if (from.tick / 10u == to.tick / 10u) return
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
        if (live.history == shown.history && live.arrivals == shown.arrivals &&
            live.lines == shown.lines && live.budget == shown.budget) return
        update {
            history = live.history
            arrivals = live.arrivals
            lines = live.lines
            budget = live.budget
        }
    }
}

// Open the bus tool on its manager, or ask the open one. Opening again
// starts afresh, as on iOS.
fun Session.buses(request: Transit.Request = Transit.Request.Open) {
    if (loading) return
    val open = tool as? BusTool
    if (request != Transit.Request.Open) {
        open?.request(request)
        return
    }
    (open ?: BusTool(this).also(::open)).request(request)
}
