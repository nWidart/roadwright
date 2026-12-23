package com.playroadwright.study

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.study.MapStudy
import com.playroadwright.game.towns.Camera

// What the map only draws, for TalkBack: the worst junctions, the labels
// on new roads and what the links of a picked building carry. Nothing here
// takes touches, so they go to the map underneath.
@Composable
fun SpokenMap(session: Session, study: MapStudy) = Box(Modifier.fillMaxSize()) {
    for (thing in study.spoken) {
        val box = thing.box
        Box(
            Modifier.offset(box.minX.dp, box.minY.dp).size(box.width.dp, box.height.dp).semantics {
                contentDescription = thing.words
                thing.place?.let { place ->
                    onClick("Show it in the middle of the map") {
                        session.lookAt(place)
                        true
                    }
                }
            })
    }
}

private fun Session.lookAt(place: Point) {
    camera = Camera(place.x, place.y, viewed?.zoom ?: 1.0)
    saveCamera()
}
