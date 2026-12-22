package com.playroadwright.inspection

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.buildings.LocalLots
import com.playroadwright.buildings.LotArt
import com.playroadwright.caption
import com.playroadwright.fontAboveNormal
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.inspection.InspectionDetail
import com.playroadwright.game.letters.pickedLetter
import com.playroadwright.game.letters.selectedLetter
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.letters.LetterDetails
import com.playroadwright.letters.ThanksCard
import com.playroadwright.paper
import com.playroadwright.progression.Pill
import com.playroadwright.roads.advanced.RoadActions
import com.playroadwright.roads.highways.InspectedRampActions
import com.playroadwright.roads.removalRed
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.windowHeight
import com.playroadwright.shared.windowWidth
import com.playroadwright.sun
import java.text.NumberFormat

val cardText = TextStyle(color = ink, fontSize = 13.sp)
val cardBold = cardText.copy(fontWeight = FontWeight.Bold)
// What a resident wrote, a little larger than the rest of the card.
val cardQuote = cardText.copy(fontSize = 15.sp)

// Numbers on a card with at most `decimals` places, in the language the
// screen shows, as iOS formats them.
@Composable
fun rememberNumbers(decimals: Int): NumberFormat {
    val locale = LocalConfiguration.current.locales[0]
    return remember(locale, decimals) { NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = decimals } }
}

// The rounded paper of a card over the map.
fun Modifier.card(): Modifier = shadow(5.dp, RoundedCornerShape(22.dp), ambientColor = ink, spotColor = ink)
    .background(paper, RoundedCornerShape(22.dp))

// The card above the play bar: what was tapped on the map, or the thanks
// of a resident. It stays on the map so the clock, Undo and the next tap
// all keep working. `modifier` marks it as floating over the map.
@Composable
fun InspectionCards(inspection: Inspection, modifier: Modifier, layers: MapLayers) {
    val lots = LocalLots.current
    val detail = inspection.inspector.detail
    val heart = inspection.letters.reading
    // A phone on its side keeps the card to the right, so a followed
    // vehicle stays visible in the middle of the screen.
    val short = windowHeight() < 480.dp
    val width = if (short) minOf(370.dp, windowWidth() * 0.46f) else 370.dp
    Box(Modifier.fillMaxWidth(), contentAlignment = if (short) Alignment.CenterEnd else Alignment.Center) {
        if (detail != null) {
            key(inspection.inspector.request) { InspectionSheet(inspection, detail, layers, lots, short, modifier.width(width)) }
        } else if (heart != null) {
            ThanksCard(inspection, heart, modifier.width(width))
        }
    }
}

@Composable
private fun InspectionSheet(
    inspection: Inspection,
    detail: InspectionDetail,
    layers: MapLayers,
    lots: LotArt,
    short: Boolean,
    modifier: Modifier,
) {
    val inspector = inspection.inspector
    val expanded = inspector.expanded
    val density = LocalDensity.current.density.toDouble()
    val road = detail.frame.road
    val large = largeFont()
    val letterOnly = inspection.pickedLetter != null
    // The card scrolls only when the bars leave it too little room, so
    // otherwise a drag on it behaves as before.
    val scroll = rememberScrollState()
    Column(
        modifier.padding(horizontal = 8.dp).onGloballyPositioned { coordinates ->
            val box = coordinates.boundsInWindow()
            val sheet = Bounds(
                box.left / density, box.top / density, box.right / density, box.bottom / density)
            if (inspection.inspector.sheet != sheet) inspection.inspector = inspection.inspector.copy(sheet = sheet)
        }.card().verticalScroll(scroll, enabled = scroll.maxValue > 0).padding(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        // When Follow goes below the title, TalkBack still reads it before
        // Close, as the two sit side by side at other sizes.
        val followBelow = detail.canFollow && large
        Column(Modifier.semantics { isTraversalGroup = true }, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                inspector.back?.let { back ->
                    CardButton(Glyph.BACK, "Back to ${back.name}", inspection::backToBuilding)
                }
                Row(
                    Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                        .clickable(role = Role.Button, onClickLabel = if (expanded) "Collapse details" else "Expand details") {
                            inspection.inspector = inspection.inspector.opened(!expanded)
                        }.padding(start = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(if (expanded) Glyph.LESS else Glyph.MORE, size = 12.dp)
                    detail.building?.let { building ->
                        val roof = inspection.plot(building)?.let { lots.roof(it, 6f) } ?: lots.roof(building.model, 6f)
                        roof?.let { Image(it.asImageBitmap(), null, Modifier.size(34.dp)) }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Line(road?.name ?: detail.title, heading, whole = letterOnly)
                        if (road != null) {
                            Line(
                                // A no-break space keeps the unit with its number.
                                "${road.forward} forward · ${road.backward} reverse · ${road.speed}\u00A0km/h",
                                caption.copy(fontWeight = FontWeight.Bold))
                        }
                        detail.summary?.let { Line(it, caption, whole = letterOnly) }
                    }
                }
                if (detail.canFollow && !large) FollowButton(inspection)
                CardButton(
                    Glyph.CLOSE, "Close inspection", inspection::dismiss,
                    if (followBelow) Modifier.semantics { traversalIndex = 1f } else Modifier)
            }
            // Past the font size the bars stop at, Follow goes below the title,
            // which keeps the width of the card to wrap in.
            if (followBelow) {
                Row(Modifier.fillMaxWidth().padding(end = 6.dp), horizontalArrangement = Arrangement.End) {
                    FollowButton(inspection)
                }
            }
        }
        if (detail.building != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CardAction("Move", ink, "Move this building", inspection::moveInspected)
                Box(Modifier.size(1.dp, 22.dp).background(ink.copy(alpha = 0.15f)))
                CardAction("Demolish", removalRed, "Demolish this building", inspection::demolishInspected)
            }
        }
        if (detail.frame.noiseRoute.isNotEmpty()) RouteRow(inspection)
        if (expanded) {
            Divider()
            // A building has more to say, so its card is taller.
            val building = detail.building
            val room = when {
                building == null -> if (short) 120.dp else 250.dp
                short -> 150.dp
                else -> maxOf(250.dp, windowHeight() * 0.4f)
            }
            // On a phone on its side at a large font the whole card scrolls,
            // so the details do not scroll inside it as well.
            Column(
                (if (short && large) Modifier else Modifier.heightIn(max = room)
                    .verticalScroll(rememberScrollState()))
                    .padding(start = 10.dp, end = 10.dp, bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                val picked = inspector.pickedPoint
                when {
                    building != null -> BuildingDetails(inspection, detail, building, layers)
                    road != null && picked != null -> {
                        RoadActions(inspection)
                        InspectedRampActions(inspection, road.road, picked)
                        RoadDetails(road)
                        CardWords(detail.frame.note)
                    }
                    else -> {
                        // From its pin the card is about the letter, and the
                        // title says what the writer is doing. A resident
                        // tells their day first.
                        if (!letterOnly) CardWords(detail.frame.note)
                        inspection.selectedLetter?.let { LetterDetails(inspection, it) }
                        if (detail.canFollow) {
                            CardWords("White ring · current location")
                            if (detail.frame.marks.isNotEmpty()) CardWords("Green · home   Blue · work   Gold · destination")
                            if (detail.frame.route.isNotEmpty()) CardWords("Yellow line · route ahead")
                            if (detail.frame.noiseRoute.isNotEmpty()) CardWords("Dashes · observed freight route")
                            else if (detail.frame.usual.isNotEmpty()) CardWords("Dashes · usual way to work")
                        }
                    }
                }
            }
        }
    }
}

// The freight that a noise letter is about, alone on the map, or the
// letter again.
@Composable
private fun RouteRow(inspection: Inspection) {
    val alone = inspection.inspector.routeOnly
    Column(Modifier.padding(horizontal = 6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (alone) CardWords("Dashes · observed freight route")
        Pill(if (alone) "Show letter" else "Show freight route", primary = false, action = inspection::toggleRoute)
    }
}

// Follow a vehicle or a resident on the map, or Stop.
@Composable
private fun FollowButton(inspection: Inspection) {
    val following = inspection.inspector.following
    BasicText(
        if (following) "Stop" else "Follow",
        Modifier.defaultMinSize(minWidth = 44.dp, minHeight = 44.dp).background(sun, CircleShape)
            .clickable(role = Role.Button, onClick = inspection::toggleFollowing)
            .semantics { contentDescription = if (following) "Stop following" else "Follow" }
            .padding(horizontal = 12.dp, vertical = 14.dp),
        style = caption.copy(fontWeight = FontWeight.Bold))
}

// Move or Demolish, under the title of a building's card, as on iOS.
@Composable
private fun RowScope.CardAction(title: String, colour: Color, name: String, action: () -> Unit) {
    Box(
        Modifier.weight(1f).defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button, onClick = action)
            .clearAndSetSemantics { contentDescription = name },
        contentAlignment = Alignment.Center,
    ) {
        BasicText(title, style = heading.copy(color = colour))
    }
}

// One line of the card's title that ends in dots when it is too long, as
// on iOS. Past the normal font it wraps instead, so larger fonts still
// read whole, and so it does when the details do not say it again.
@Composable
private fun Line(text: String, style: TextStyle, whole: Boolean = false) = BasicText(
    text, style = style, maxLines = if (whole || fontAboveNormal()) Int.MAX_VALUE else 1, overflow = TextOverflow.Ellipsis)

// A paragraph of the card's details.
@Composable
fun CardWords(text: String, style: TextStyle = cardText) = BasicText(text, Modifier.fillMaxWidth(), style = style)

// A glyph to tap, with a name for screen readers.
@Composable
fun CardButton(glyph: Glyph, name: String, action: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier.size(44.dp).clickable(role = Role.Button, onClick = action).semantics { contentDescription = name },
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, size = 16.dp)
    }
}
