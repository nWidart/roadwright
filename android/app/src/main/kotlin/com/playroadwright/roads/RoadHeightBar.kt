package com.playroadwright.roads

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.game.Session
import com.playroadwright.game.roads.RoadOptions
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.chooseRoadHeight
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.sun

// The road heights at the right of the map while drawing, highest at
// the top, as on iOS. Tap one before the pin to set the start height,
// or after it to draw a ramp to that height. Its text stops growing
// where the bars do, as on iOS, so "Ground" fits its button.
@Composable
fun RoadHeightBar(session: Session, modifier: Modifier = Modifier) = BarText {
    val tool = session.tool as? StreetTool ?: return@BarText
    val shape = RoundedCornerShape(17.dp)
    Column(
        modifier.shadow(4.dp, shape, ambientColor = ink, spotColor = ink).background(paper, shape).padding(4.dp)
            .semantics { contentDescription = "Road height" },
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for (level in 2 downTo 0) {
            val selected = tool.options.level == level
            Box(
                Modifier.size(56.dp, 44.dp)
                    .background(if (selected) sun else Color.Transparent, RoundedCornerShape(13.dp))
                    .clickable(
                        role = Role.Button,
                        onClickLabel = if (tool.start == null) "Set the starting height" else "Set the next point's height",
                    ) { session.chooseRoadHeight(level) }
                    .semantics {
                        contentDescription = RoadOptions.name(level)
                        this.selected = selected
                    },
                contentAlignment = Alignment.Center,
            ) {
                val size = if (level == 0) 12.sp else 15.sp
                // The button already says the level's full name.
                BasicText(
                    if (level == 0) "Ground" else "L$level",
                    Modifier.clearAndSetSemantics {},
                    style = heading.copy(fontSize = size, textAlign = TextAlign.Center, fontWeight = FontWeight.Bold),
                    maxLines = 1,
                    autoSize = TextAutoSize.StepBased(minFontSize = size * 0.75f, maxFontSize = size),
                )
            }
        }
    }
}
