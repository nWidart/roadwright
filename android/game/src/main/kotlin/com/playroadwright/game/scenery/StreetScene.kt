package com.playroadwright.game.scenery

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.map.Bounds
import uniffi.roadwright_native.BusShelter
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.ParkedVehicles
import uniffi.roadwright_native.Parking
import uniffi.roadwright_native.Status

// The parked cars and the queues at the bus stops in the part of the town
// on screen. Rust is asked for them after each step, and when the camera
// moves to a new part. `plots` gives the art of the buildings, which says
// where their parking bays are. Use it from the session's thread.
class StreetScene(private val session: Session, private val plots: () -> List<PlotModel>) : Session.Watcher {
    // `queues` says how many people wait at each stop, by the index of its
    // shelter. Both are of the same step, so that a stop that was just
    // removed does not hand its people to the next one.
    class Look(val parked: ParkedVehicles, val shelters: List<BusShelter>, val queues: List<UInt>)

    // What to draw now. Null while the map is too far away for it.
    var look by mutableStateOf<Look?>(null, referentialEqualityPolicy())
        private set

    // The part of the map to read, a bit more than what is on screen.
    private var area: Bounds? = null
    private var asked = false
    private var next: Look? = null

    // The bays of the open town. Only the game's own thread uses these.
    private var parking = Parking()
    private var laidOut: MapPaths? = null

    init {
        session.watch(this)
    }

    // The camera shows this part of the map.
    fun view(visible: Bounds, zoom: Double) {
        if (zoom < LEAST_ZOOM) {
            area = null
            if (look != null) look = null
            return
        }
        if (area?.contains(visible) == true) return
        area = visible.inset(-visible.width * ROOM, -visible.height * ROOM)
        if (asked) return
        asked = true
        session.enqueue {
            asked = false
            look = read(session.map)
        }
    }

    override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
        if (previous == null) parking = Parking()
        next = read(map)
    }

    override fun shown(previous: Status?, status: Status) {
        look = next.takeIf { area != null }
        next = null
    }

    private suspend fun read(map: MapPaths?): Look? {
        val area = area ?: return null
        if (map == null) return null
        val parking = parking
        return session.ask { game -> read(game, map, parking, area) }
    }

    private fun read(game: Game, map: MapPaths, parking: Parking, area: Bounds): Look {
        if (laidOut !== map) {
            laidOut = map
            val ids = map.scenery.details?.parkingPlots.orEmpty()
            val art = plots()
            parking.setLots(map.lots.zip(ids) { lot, id -> art.art(lot.plot)?.parking(lot.plot, id) }.filterNotNull())
        }
        val life = game.streetLife(area.minX.toFloat(), area.minY.toFloat(), area.maxX.toFloat(), area.maxY.toFloat())
        return Look(parking.vehicles(life), map.scenery.details?.shelters.orEmpty(), life.queues)
    }

    private companion object {
        // Further out than this a parked car is a pixel or two.
        const val LEAST_ZOOM = 0.3
        // How far past the screen to read, as a share of it.
        const val ROOM = 0.25
    }
}
