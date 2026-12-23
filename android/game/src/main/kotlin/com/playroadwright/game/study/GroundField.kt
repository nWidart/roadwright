package com.playroadwright.game.study

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.overlays.MapLayers
import uniffi.roadwright_native.FieldMode
import uniffi.roadwright_native.FieldPicture
import uniffi.roadwright_native.FieldPlace
import uniffi.roadwright_native.FieldProposal
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.fieldCovers

// The noise and the air over the ground in sight, as one picture. Rust
// makes it when a layer opens, when the view leaves the last picture and
// when what makes the noise or the smoke changes. Use it from the
// session's thread.
class GroundField(private val session: Session, private val layers: MapLayers) : Session.Watcher {
    // What a picture shows.
    data class Subject(val mode: FieldMode, val proposal: FieldProposal? = null)

    class Shown(val subject: Subject, val picture: FieldPicture) {
        // The colour of each pixel as 0xAARRGGBB, row by row from the top.
        // The colours are not multiplied by alpha any more.
        val colours = colours(picture.rgba)

        // Whether it still serves this part of the map.
        fun covers(view: Bounds): Boolean = fieldCovers(
            picture.ground, view.minX.toFloat(), view.minY.toFloat(), view.maxX.toFloat(), view.maxY.toFloat())
    }

    // Null while no field shows, and in a town with the old rules.
    var shown by mutableStateOf<Shown?>(null, referentialEqualityPolicy())
        private set

    // What the key says about the colours. The last words stay while the
    // next picture is made, so the key does not jump.
    var hint by mutableStateOf("")
        private set

    private var view: Bounds? = null
    private var asked = false
    private var next: Shown? = null

    init {
        session.watch(this)
    }

    // A building that is being placed shows what it would add, also with no
    // layer open. One that moves takes along what it adds where it stands.
    private fun subject(): Subject? {
        val tool = session.tool as? BuildingTool
        tool?.site?.plot?.takeIf { tool.overField }?.let { plot ->
            val from = tool.selection?.plot?.let { FieldPlace(it.x, it.y) }
            return Subject(layers.shownLayer?.field ?: FieldMode.BOTH, FieldProposal(plot.x, plot.y, plot.model, from))
        }
        val layer = layers.overlay?.takeIf { it.showsField } ?: return null
        return layer.layer.field?.let(::Subject)
    }

    // The map shows this part of the town. Call it whenever the map looks
    // again at what the session shows.
    fun look(visible: Bounds) {
        view = visible
        val subject = subject()
        if (subject == null || session.loading) {
            if (shown != null) shown = null
            return
        }
        val now = shown
        if (asked || visible.width <= 0 || visible.height <= 0 || now?.subject == subject && now.covers(visible)) return
        asked = true
        session.enqueueAside {
            asked = false
            // The player may have turned to something else since.
            val wanted = subject() ?: return@enqueueAside
            val area = view ?: return@enqueueAside
            val picture = session.ask { read(it, wanted, area) }
            // Nor may it show a building that went up or away meanwhile.
            if (subject() != null) show(picture)
        }
    }

    private fun show(next: Shown?) {
        next?.picture?.hint?.takeIf { it.isNotEmpty() && it != hint }?.let { hint = it }
        shown = next
    }

    private fun read(game: Game, subject: Subject, area: Bounds): Shown? = game.environmentField(
        area.minX.toFloat(), area.minY.toFloat(), area.maxX.toFloat(), area.maxY.toFloat(), subject.mode, subject.proposal,
    )?.let { Shown(subject, it) }

    // The next picture shows with the step or the edit that changed it, so
    // it never tells of a building that is gone.
    override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
        next = shown.takeIf { previous != null } ?: return
        val now = next ?: return
        val area = view ?: return
        val wanted = subject()
        if (wanted == null) {
            next = null
            return
        }
        val edited = map !== session.map
        if (!edited && previous != null && previous.tick / 10u == status.tick / 10u) return
        next = session.ask { game ->
            if (!edited && wanted == now.subject && game.environmentRevision(wanted.mode) == now.picture.revision) now
            else read(game, wanted, area)
        }
    }

    override fun shown(previous: Status?, status: Status) {
        if (next !== shown) show(next)
        next = null
    }

    companion object {
        internal fun colours(rgba: ByteArray) = IntArray(rgba.size / 4) { i ->
            val alpha = rgba[4 * i + 3].toInt() and 255
            fun part(at: Int) = if (alpha == 0) 0 else minOf(255, ((rgba[4 * i + at].toInt() and 255) * 255 + alpha / 2) / alpha)
            alpha shl 24 or (part(0) shl 16) or (part(1) shl 8) or part(2)
        }
    }
}
