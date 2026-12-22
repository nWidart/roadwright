package com.playroadwright.game.progression

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import java.util.WeakHashMap
import uniffi.roadwright_native.SuggestedStreet

// A first street drawn on the map to copy, in a made-up town with no road
// yet. It is only a sketch: the player still draws the street. Any change
// to the map takes it away, as on the web.
class StreetSketch internal constructor(private val session: Session) {
    // What Rust answered for this map. No street: there is no dry spot
    // near farmland.
    private class Answer(val map: MapPaths, val street: SuggestedStreet?)

    private var answer by mutableStateOf<Answer?>(null)
    private val current: Answer? get() = answer?.takeIf { it.map === session.map }

    val street: SuggestedStreet? get() = current?.street
    val missing: Boolean get() = current?.let { it.street == null } == true

    // Show the sketch with the street tool in hand, and the whole street in
    // the view, which is `width` by `height` points. Or hide it again.
    fun toggle(width: Double, height: Double) {
        if (street != null) return hide()
        val map = session.map ?: return
        if (session.loading || session.drawing) return
        session.enqueue {
            val found = session.ask { it.suggestStreet() }
            if (session.map !== map || session.loading || session.drawing) return@enqueue
            answer = Answer(map, found)
            if (found == null) return@enqueue
            session.street(StreetTool.roads[0])
            session.camera = found.camera(width, height)
        }
    }

    fun hide() {
        answer = null
    }

    private fun SuggestedStreet.camera(width: Double, height: Double): Camera {
        val wide = maxOf(1.0, (toX - fromX).toDouble())
        val high = maxOf(1.0, (toY - fromY).toDouble())
        val zoom = minOf(CLOSE_UP, (width - MARGIN) / wide, (height - MARGIN) / high)
        return Camera((fromX + toX) / 2.0, (fromY + toY) / 2.0, zoom)
    }

    private companion object {
        // The closest the camera goes, and the room around the street, as
        // `showStreet` in the web's app/src/map/camera.ts.
        const val CLOSE_UP = 3.0
        const val MARGIN = 64
    }
}

private val sketches = WeakHashMap<Session, StreetSketch>()

val Session.streetSketch: StreetSketch
    get() = sketches.getOrPut(this) { StreetSketch(this) }
