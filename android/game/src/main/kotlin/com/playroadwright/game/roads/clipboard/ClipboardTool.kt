package com.playroadwright.game.roads.clipboard

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.price
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import java.util.WeakHashMap
import uniffi.roadwright_native.ClipboardPreview
import uniffi.roadwright_native.ClipboardTarget
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

// What the clipboard can do with the last preview, and what it sounds like.
enum class ClipboardAction(val cue: Cue) {
    COPY(Cue.CHOOSE), CUT(Cue.DEMOLISH), PASTE(Cue.PLACE);

    fun apply(game: Game, id: ULong): Boolean = when (this) {
        COPY, CUT -> game.takeArea(id, this == CUT)
        PASTE -> game.placeArea(id)
    }
}

// Copy, cut and paste an area of the town. Drag or tap two corners to
// select a box, then Copy or Cut it. The tool then pastes: tap or drag to
// see where the copy would go, then Paste. Ported from the iOS
// ClipboardTool and the clipboard part of the iOS session. Rust holds the
// copy itself and the one preview it may confirm.
class ClipboardTool(private val session: Session) : Tool {
    private val memory = session.clipboardMemory
    // Whether the box takes roads, buildings or both.
    val roads: Boolean get() = memory.roads
    val buildings: Boolean get() = memory.buildings
    // What the last Copy or Cut took, such as "1 segment · 5 buildings".
    val contents: String? get() = memory.contents
    var pasting by mutableStateOf(false)
        private set
    override var busy by mutableStateOf(false)
        private set
    // The first corner of a box tapped out in two taps.
    var first by mutableStateOf<Point?>(null)
        private set
    var box by mutableStateOf<Bounds?>(null)
        private set
    // Where the copy goes, once a finger lifted while pasting.
    var destination by mutableStateOf<Point?>(null)
        private set
    // The box under a finger that has not lifted yet.
    var hover by mutableStateOf<Bounds?>(null)
        private set
    var moving by mutableStateOf(false)
        private set
    var preview by mutableStateOf<ClipboardPreview?>(null)
        private set
    // Every preview asked for, and every one asked for with no finger
    // moving, as iOS counts them in the session. A filter asks too.
    private var requests = 0
    private var contacts = 0

    val hasCopy: Boolean get() = contents != null
    // Copy, Cut and Paste are off while an edit waits, as the whole iOS
    // bar is.
    val canTake: Boolean get() = !pasting && !moving && !busy && box != null && preview?.allowed == true
    val canPaste: Boolean get() = pasting && !moving && !busy && destination != null && preview?.allowed == true
    val selection: Bounds? get() = if (moving) hover else box
    val hasSelection: Boolean get() = first != null || box != null || destination != null

    val target: ClipboardTarget?
        get() {
            val destination = destination
            if (pasting && destination != null) return ClipboardTarget.Paste(destination.x.toFloat(), destination.y.toFloat())
            val selection = selection ?: return null
            return ClipboardTarget.Box(
                selection.minX.toFloat(), selection.minY.toFloat(), selection.maxX.toFloat(), selection.maxY.toFloat(),
                roads, buildings)
        }

    // Only a release fixes a corner or a destination. A second finger can
    // interrupt a drag without losing the previous box or paste position.
    override fun touch(stroke: Stroke, ended: Boolean) {
        if (busy) return
        moving = !ended
        val point = stroke.point
        if (pasting) {
            if (ended) destination = point
            preview(ClipboardTarget.Paste(point.x.toFloat(), point.y.toFloat()), feedback = ended)
            return
        }
        val start = first ?: stroke.origin
        val drawn = Bounds(minOf(start.x, point.x), minOf(start.y, point.y), maxOf(start.x, point.x), maxOf(start.y, point.y))
        hover = drawn
        if (ended) {
            if (first == null && !stroke.dragged) {
                first = point
                box = null
            } else {
                box = drawn
                first = null
            }
            hover = null
        }
        preview(target, feedback = ended)
    }

    // A second finger while an edit waits keeps the preview the edit
    // confirms. The edit then resets the tool.
    override fun cancelTouch() {
        if (busy) return
        moving = false
        hover = null
        preview(target)
    }

    override val canGoBack: Boolean get() = hasSelection

    // Back drops the box, its first corner or the paste position. The iOS
    // bar is off during an edit, so Back waits for it here.
    override fun back(): Boolean {
        if (busy) return true
        if (!hasSelection) return false
        reset(pasting)
        session.cancelTouch()
        return true
    }

    override fun replayed(redo: Boolean, note: Any?) = reset(pasting)

    // Count roads, buildings or both in the box.
    fun filter(roads: Boolean, buildings: Boolean) {
        if (pasting || busy || moving) return
        memory.roads = roads
        memory.buildings = buildings
        preview(target)
    }

    // Leave pasting and select another box.
    fun newSelection() {
        if (busy) return
        reset(pasting = false)
        session.cancelTouch()
    }

    // Paste the last copy again.
    fun resumePaste() {
        if (!hasCopy || busy) return
        reset(pasting = true)
        session.cancelTouch()
    }

    // Copy or cut the preview the player saw, by its id. Cut asks first.
    fun takeArea(cut: Boolean, id: ULong) {
        if (!canTake || preview?.id != id) return
        commit(if (cut) ClipboardAction.CUT else ClipboardAction.COPY)
    }

    fun pasteArea() {
        if (!canPaste) return
        commit(ClipboardAction.PASTE)
    }

    private fun reset(pasting: Boolean) {
        this.pasting = pasting
        first = null
        box = null
        destination = null
        hover = null
        moving = false
        preview = null
    }

    // Ask Rust for the preview of a box or a paste. While a finger moves,
    // the last preview stays until the next one comes, so a large copy
    // shows while it is dragged. A release or a pinch drops every answer
    // from that finger.
    private fun preview(target: ClipboardTarget?, feedback: Boolean = false) {
        val request = ++requests
        if (!moving) {
            contacts += 1
            preview = null
        }
        val contact = contacts
        if (target == null) return
        session.enqueue {
            if (request != requests || session.tool !== this) return@enqueue
            val draft = session.ask { it.previewClipboard(target) }
            if (contact != contacts || session.tool !== this) return@enqueue
            preview = draft
            if (feedback) session.cue(if (draft?.allowed == true) Cue.CHOOSE else Cue.REFUSED)
        }
    }

    // Copy changes only what Rust holds on the clipboard, so Undo has
    // nothing to take back. Cut and Paste change the town.
    private fun commit(action: ClipboardAction) {
        if (busy) return
        val draft = preview ?: return
        busy = true
        session.enqueue {
            try {
                if (session.tool !== this || preview?.id != draft.id) return@enqueue
                if (action == ClipboardAction.COPY) {
                    if (session.ask { action.apply(it, draft.id) } != true) throw EditError()
                } else {
                    session.commit(by = this) { action.apply(it, draft.id) }
                }
                memory.contents = draft.summary
                reset(pasting = true)
                session.cue(action.cue)
            } finally {
                busy = false
            }
        }
    }

    // The line above the bar. The app adds the filters under it.
    override val hint: Hint
        get() {
            val draft = preview
            if (pasting) {
                val contents = contents.orEmpty()
                if (draft == null) return Hint("$contents · Tap or drag to preview")
                return if (draft.allowed)
                    Hint("$contents · ${price(draft.cost, draft.upkeep)}")
                else Hint(draft.note, refused = true)
            }
            return Hint(
                when {
                    !roads && !buildings -> "Choose roads, buildings or both"
                    first != null && !moving -> "Tap the opposite corner"
                    draft == null -> "Drag or tap two corners · Pan and zoom with two fingers"
                    !draft.allowed -> "No whole items selected · Try a larger box"
                    draft.cost < 0 ->
                        "Cut refunds ${dollars(-draft.cost, signed = false)}${upkeepNote(draft.upkeep)} · " +
                            "Copy keeps the original"
                    else -> "Copy keeps the original"
                })
        }
}

// What a copy holds, such as "1 segment · 5 buildings".
val ClipboardPreview.summary: String
    get() = listOfNotNull(
        roads.size.takeIf { it > 0 }?.let { if (it == 1) "1 segment" else "$it segments" },
        plots.size.takeIf { it > 0 }?.let { if (it == 1) "1 building" else "$it buildings" },
    ).joinToString(" · ")

// What the clipboard keeps while the player moves between tools: the
// filters and what was copied, for Paste previous copy. The iOS session
// keeps them. Rust holds the copy itself, so a new town forgets it all.
class ClipboardMemory : Session.Watcher {
    var roads by mutableStateOf(true)
    var buildings by mutableStateOf(true)
    var contents by mutableStateOf<String?>(null)

    override fun shown(previous: Status?, status: Status) {
        if (previous != null) return
        roads = true
        buildings = true
        contents = null
    }
}

private val clipboards = WeakHashMap<Session, ClipboardMemory>()

internal val Session.clipboardMemory: ClipboardMemory
    get() = clipboards.getOrPut(this) { ClipboardMemory().also(::watch) }

// Open the clipboard. The road catalogue's Copy area card calls this.
fun Session.openClipboard() {
    if (loading || map == null || tool is ClipboardTool) return
    keepRoadOptions()
    open(ClipboardTool(this))
}
