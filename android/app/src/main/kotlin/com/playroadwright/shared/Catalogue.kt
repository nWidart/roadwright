package com.playroadwright.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.fontAboveNormal
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.sun

// The sheet that every catalogue shares: roads, buildings and layouts. A
// title, tabs for the categories, the options of the category, a grid of
// cards and a footer. On a short screen the tabs share one row with the
// close button. Ported from the iOS Catalogue. The title, the info and
// the tabs stop growing at the size of the bars, so they keep their line
// at the largest font. From there on, as on iOS, the cards are wider, so
// a long name keeps its words whole.
@Composable
fun Catalogue(
    title: String,
    tabs: List<Pair<String, Glyph>>,
    category: Int,
    choose: (Int) -> Unit,
    close: () -> Unit,
    info: @Composable () -> Unit = {},
    options: @Composable () -> Unit = {},
    footer: @Composable () -> Unit = {},
    cards: LazyGridScope.() -> Unit,
) {
    val compact = windowHeight() < 480.dp
    Column(
        Modifier.padding(start = 14.dp, end = 14.dp, top = if (compact) 8.dp else 16.dp, bottom = 4.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        BarText {
            if (compact) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { Categories(tabs, category, choose) }
                    CloseButton(close)
                }
            } else {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    BasicText(title, style = heading.copy(fontSize = 22.sp))
                    Box(Modifier.weight(1f)) { info() }
                    CloseButton(close)
                }
                Categories(tabs, category, choose)
            }
        }
        options()
        LazyVerticalGrid(
            GridCells.Adaptive(catalogueCardWidth()),
            Modifier.weight(1f, fill = false),
            horizontalArrangement = Arrangement.spacedBy(9.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            content = cards,
        )
        footer()
    }
}

// The narrowest a card may be. iOS widens the cards at its accessibility
// sizes, which start past the size the bars stop at.
@Composable
fun catalogueCardWidth(): Dp = if (largeFont()) 155.dp else 98.dp

@Composable
private fun CloseButton(close: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(role = Role.Button, onClick = close)
            .semantics { contentDescription = "Close catalogue" },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(32.dp).background(ink.copy(alpha = 0.07f), CircleShape), contentAlignment = Alignment.Center) {
            GlyphImage(Glyph.CLOSE, size = 14.dp)
        }
    }
}

@Composable
private fun Categories(tabs: List<Pair<String, Glyph>>, category: Int, choose: (Int) -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(ink.copy(alpha = 0.06f), RoundedCornerShape(16.dp)).padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for ((index, tab) in tabs.withIndex()) {
            val selected = index == category
            Column(
                Modifier.weight(1f).defaultMinSize(minHeight = 54.dp)
                    .background(if (selected) sun else Color.Transparent, RoundedCornerShape(13.dp))
                    .clickable(role = Role.Tab) { choose(index) }.semantics { this.selected = selected },
                verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                GlyphImage(tab.second, size = 18.dp)
                // A long name shrinks, then ends in dots. At the normal
                // font it stops at 78%, as on iOS. Past it, it goes to 60%,
                // so the tab names still fit a phone at the largest font
                // and display size.
                BasicText(
                    tab.first, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    autoSize = if (fontAboveNormal()) LARGE_TAB_SIZE else TAB_SIZE)
            }
        }
    }
}

private val TAB_SIZE = TextAutoSize.StepBased(minFontSize = caption.fontSize * 0.78f, maxFontSize = caption.fontSize)
private val LARGE_TAB_SIZE = TextAutoSize.StepBased(minFontSize = caption.fontSize * 0.6f, maxFontSize = caption.fontSize)

// The frame of a card. The chosen one is yellow with a dark edge.
fun Modifier.catalogueCard(selected: Boolean): Modifier {
    val shape = RoundedCornerShape(15.dp)
    return clip(shape).background(if (selected) sun.copy(alpha = 0.28f) else Color.White)
        .border(if (selected) 2.dp else 1.dp, if (selected) ink else ink.copy(alpha = 0.2f), shape)
        .semantics { this.selected = selected }
}

// A line across the sheet above its footer.
@Composable
fun Divider() {
    Spacer(Modifier.fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.12f)))
}

// The name and details of a card, under its picture.
@Composable
fun CardText(name: String, details: String) {
    Column(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 82.dp).padding(4.dp),
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BasicText(name, style = heading.copy(fontSize = 14.sp, textAlign = TextAlign.Center))
        BasicText(details, style = caption.copy(color = ink.copy(alpha = 0.77f), textAlign = TextAlign.Center))
    }
}
