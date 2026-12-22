package com.playroadwright.game.study

import com.playroadwright.game.Session
import com.playroadwright.game.overlays.MapLayers

// What the map tells beside the open layer. Make one with the session and
// use it from the session's thread.
class MapStudy(session: Session, layers: MapLayers) {
    val field = GroundField(session, layers)
}
