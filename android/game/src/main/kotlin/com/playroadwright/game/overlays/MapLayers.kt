package com.playroadwright.game.overlays

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

// The map layer over the town, beside the tools. Ported from the layer
// parts of the iOS Session. Make one with the session and use it from the
// session's thread. Layers and filters stay out of saves, and the layer
// stays on in another town.
class MapLayers(val session: Session) : Session.Watcher {
    // The layer the map shows, or null with none. A new reading is always
    // a change: never compare their long lists.
    var overlay by mutableStateOf<TrafficOverlay?>(null, referentialEqualityPolicy())
        private set

    // The layer shown, which changes far less often than its readings.
    val shownLayer by derivedStateOf { overlay?.layer }

    // The layer whose key the player folded, or null.
    var foldedKey by mutableStateOf<MapLayer?>(null)

    // The zoom the map shows, which sets how close marks of bus demand join.
    private var overlayZoom = 1.0

    // Reads a layer from the town. Checks swap in one that fails.
    internal var reading: (Game, MapLayer, MapPaths, TrafficOverlay?, Int?, Double) -> TrafficOverlay =
        TrafficOverlay.Companion::read

    init {
        session.watch(this)
    }

    private suspend fun read(
        layer: MapLayer, map: MapPaths, size: Double, filter: Int? = null, previous: TrafficOverlay? = null,
    ): TrafficOverlay? = session.ask { reading(it, layer, map, previous, filter, size) }

    // Show what `next` reads. A reading that fails drops the layer, as on
    // iOS, so the old reading never stays on the map as if it were
    // current. The failure still goes on to the session, which tells the
    // player. A session that is closing keeps what it shows.
    private suspend fun replace(next: suspend () -> TrafficOverlay?) {
        overlay = try {
            next()
        } catch (failure: Exception) {
            currentCoroutineContext().ensureActive()
            overlay = null
            throw failure
        }
    }

    // Read the shown layer again with its filter, keeping what it can.
    private suspend fun reread(current: TrafficOverlay, map: MapPaths, size: Double = current.surveySize(overlayZoom)) =
        read(current.layer, map, size, current.filter, current)

    // The map view tells the zoom it shows. Bus demand marks join or part
    // when the zoom crosses a district size.
    fun updateOverlayZoom(zoom: Double) {
        val changed = DemandSurvey.districtSize(overlayZoom) != DemandSurvey.districtSize(zoom)
        overlayZoom = zoom
        if (!changed || overlay?.survey == null) return
        session.enqueue {
            val current = overlay ?: return@enqueue
            val survey = current.survey ?: return@enqueue
            val map = session.map ?: return@enqueue
            val size = current.surveySize(overlayZoom)
            if (size == survey.size) return@enqueue
            replace { reread(current, map, size) }
        }
    }

    // Show only one band of the key, or all of them with null. The band
    // that is already chosen shows all again.
    fun filterLayer(band: Int?) {
        session.enqueue {
            val current = overlay ?: return@enqueue
            val map = session.map ?: return@enqueue
            if (band != null && band !in current.counts.indices) return@enqueue
            replace {
                read(
                    current.layer, map, DemandSurvey.districtSize(overlayZoom),
                    if (current.filter == band) null else band, current)
            }
        }
    }

    // The freight layer shows only the links of the building on the card.
    // Call it in the queue, after Rust has another pick or none. What Find
    // next marked belongs to the pick before.
    suspend fun picked() {
        val current = overlay?.takeIf { it.layer == MapLayer.LOGISTICS } ?: return
        val map = session.map ?: return
        replace { reread(current.marked(null), map) }
    }

    // Move the camera to the next match of the filter, on a screen `width`
    // by `height` points.
    fun findNext(width: Double, height: Double) {
        session.enqueue {
            val (next, focus) = overlay?.findNext(width, height, overlayZoom) ?: return@enqueue
            overlay = next
            session.camera = focus
        }
    }

    // Show a layer, or none with null.
    fun showLayer(layer: MapLayer?) {
        session.enqueue {
            session.cue(Cue.CHOOSE)
            val map = session.map
            replace { if (layer == null || map == null) null else read(layer, map, DemandSurvey.districtSize(overlayZoom)) }
        }
    }

    // Read the layer again once the clock stops, so a paused map shows the
    // step it stopped on. The screen calls this when play stops, since the
    // session tells its watchers of steps and not of a pause.
    fun clockStopped() {
        if (session.loading || overlay == null) return
        session.enqueue {
            val current = overlay ?: return@enqueue
            val map = session.map ?: return@enqueue
            if (session.playing) return@enqueue
            replace { reread(current, map) }
        }
    }

    // The reading that shows with the next status, and whether there is
    // one. It is read before the status and its map show, so the layer
    // never runs ahead of the map or behind it.
    private var answer: TrafficOverlay? = null
    private var answered = false

    // Never reuse a survey across an edit or a change of town. A new town
    // drops the filter. A reading that fails drops the layer when the new
    // status shows, as with `replace`.
    override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
        answer = null
        answered = false
        val current = overlay ?: return
        if (map == null) return
        val size = DemandSurvey.districtSize(overlayZoom)
        val step = previous != null && previous.tick != status.tick && map === session.map
        // While the town plays, most layers read again only now and then.
        if (step && session.playing && !current.layer.needsRefresh(previous.tick, status.tick)) return
        // A failed reading leaves `answer` null, which `shown` shows. A
        // session that is closing never reaches `shown`.
        try {
            answer = when {
                previous == null -> read(current.layer, map, size)
                step -> reread(current, map)
                else -> read(current.layer, map, size, current.filter)
            }
        } finally {
            answered = true
        }
    }

    override fun shown(previous: Status?, status: Status) {
        if (answered) overlay = answer
        answer = null
        answered = false
    }
}
