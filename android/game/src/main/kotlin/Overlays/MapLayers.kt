package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.TownReading

// The map layer over the town and the town statistics, beside the tools.
// Ported from the layer parts of the iOS Session. Make one with the
// session and use it from the session's thread. Layers, filters and
// readings stay out of saves, and the layer stays on in another town.
class MapLayers(val session: Session) : Session.Watcher {
    // The layer the map shows, or null with none. A new reading is always
    // a change: never compare their long lists.
    var overlay by mutableStateOf<TrafficOverlay?>(null, referentialEqualityPolicy())
        private set

    // The zoom the map shows, which sets how close marks of bus demand join.
    private var overlayZoom = 1.0

    init {
        session.watch(this)
    }

    private suspend fun read(
        layer: MapLayer, map: MapPaths, size: Double, filter: Int? = null, previous: TrafficOverlay? = null,
    ): TrafficOverlay? = session.ask { TrafficOverlay.read(it, layer, map, previous, filter, size) }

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
            overlay = read(current.layer, map, size, current.filter, current)
        }
    }

    // Show only one band of the key, or all of them with null. The band
    // that is already chosen shows all again.
    fun filterLayer(band: Int?) {
        session.enqueue {
            val current = overlay ?: return@enqueue
            val map = session.map ?: return@enqueue
            if (band != null && band !in current.counts.indices) return@enqueue
            overlay = read(
                current.layer, map, DemandSurvey.districtSize(overlayZoom), if (current.filter == band) null else band,
                current)
        }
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
            overlay = if (layer == null || map == null) null else read(layer, map, DemandSurvey.districtSize(overlayZoom))
        }
    }

    // Read the layer again once the clock stops, so a paused map shows the
    // step it stopped on. The screen calls this when play stops.
    fun clockStopped() {
        if (session.loading || overlay == null) return
        session.enqueue {
            val current = overlay ?: return@enqueue
            val map = session.map ?: return@enqueue
            if (session.playing) return@enqueue
            overlay = read(current.layer, map, current.surveySize(overlayZoom), current.filter, current)
        }
    }

    // The town's readings this session, one every 30 game minutes, after
    // what is queued before.
    suspend fun statistics(): List<TownReading> {
        var readings = emptyList<TownReading>()
        session.enqueue { readings = session.ask { it.statistics() }.orEmpty() }.join()
        return readings
    }

    // The reading for steps under way, and whether the steps kept the map.
    // It shows with their status, so the layer never runs ahead of the map.
    private var answer: TrafficOverlay? = null
    private var kept = false

    override suspend fun stepping(from: Status, to: Status) {
        answer = null
        kept = false
        val current = overlay ?: return
        // A new building or level brings a new map, read once it shows.
        if (from.buildings != to.buildings || from.level != to.level) return
        kept = true
        if (session.playing && from.tick != to.tick && !current.layer.needsRefresh(from.tick, to.tick)) return
        val map = session.map ?: return
        answer = read(current.layer, map, current.surveySize(overlayZoom), current.filter, current)
    }

    // Never reuse a survey across an edit or a change of town. A new town
    // drops the filter.
    override fun shown(previous: Status?, status: Status) {
        val next = answer
        val stepped = kept
        answer = null
        kept = false
        if (next != null) overlay = next
        if (stepped || overlay == null) return
        session.enqueue {
            val current = overlay ?: return@enqueue
            val map = session.map ?: return@enqueue
            overlay = read(
                current.layer, map, DemandSurvey.districtSize(overlayZoom), if (previous == null) null else current.filter)
        }
    }
}
