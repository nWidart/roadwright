package com.playroadwright.game.study

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.overlays.MapLayers

// What the map tells beside the open layer. Make one with the session and
// use it from the session's thread.
class MapStudy(session: Session, layers: MapLayers) {
    val field = GroundField(session, layers)
    val marks = RoadMarks(session)
    val held = HeldReading(session, layers)

    // What a screen reader finds on the map. The map sets it as it draws.
    var spoken by mutableStateOf(emptyList<Spoken>())
}
