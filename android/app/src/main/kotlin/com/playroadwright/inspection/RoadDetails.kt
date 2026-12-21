package com.playroadwright.inspection

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import uniffi.roadwright_native.InspectedRoad

// The road under inspection. The edits iOS offers here, such as Add lane
// and Upgrade, come with the road edits.
@Composable
fun RoadDetails(road: InspectedRoad) {
    var properties by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
            .clickable(role = Role.Button, onClickLabel = if (properties) "Hide properties" else "Show properties") {
                properties = !properties
            },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText("Properties", Modifier.weight(1f), style = cardBold)
        GlyphImage(if (properties) Glyph.LESS else Glyph.FORWARD, size = 14.dp)
    }
    if (properties) {
        val numbers = rememberNumbers(2)
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            CardWords("Width · ${numbers.format(road.width)} m")
            CardWords("Forward lanes · ${road.forward}" + if (road.busForward) " including a bus lane" else "")
            CardWords("Reverse lanes · ${road.backward}" + if (road.busBackward) " including a bus lane" else "")
            CardWords("Speed limit · ${road.speed} km/h")
        }
    }
}
