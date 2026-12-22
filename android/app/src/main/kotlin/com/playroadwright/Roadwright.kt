package com.playroadwright

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.areas.AreaCover
import com.playroadwright.areas.underAreaPlanner
import com.playroadwright.buildings.LocalLots
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.roads.showsRoadHeights
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import com.playroadwright.inspection.InspectionCards
import com.playroadwright.land.LandSiteCard
import com.playroadwright.map.INK
import com.playroadwright.map.paint
import com.playroadwright.overlays.LayerButton
import com.playroadwright.overlays.MapLayerKey
import com.playroadwright.playback.PlaybackControls
import com.playroadwright.playback.TownBalance
import com.playroadwright.progression.GoalGuideCard
import com.playroadwright.progression.LevelButton
import com.playroadwright.progression.ProgressBanner
import com.playroadwright.progression.showGoals
import com.playroadwright.roads.RoadHeightBar
import com.playroadwright.roads.advanced.LocalRoadEditSheets
import com.playroadwright.shared.FoldDialog
import com.playroadwright.shared.FoldPart
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.LocalFold
import com.playroadwright.shared.MenuButton
import com.playroadwright.shared.PlayMenu
import com.playroadwright.shared.SavedGamesButton
import com.playroadwright.shared.SheetHost
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.ToolLabel
import com.playroadwright.shared.barRoomWidth
import com.playroadwright.shared.floating
import com.playroadwright.shared.foldInsets
import com.playroadwright.shared.menuFills
import com.playroadwright.shared.rememberFold
import com.playroadwright.shared.underSheet
import com.playroadwright.shared.windowHeight
import com.playroadwright.study.SpokenMap
import com.playroadwright.transit.LocalMapLayers

val ink = Color(paint(INK))
val paper = Color(0xFFFFFCF5)
val sun = Color(0xFFFFD84D)

// Digits all have one width, so a running clock does not shake.
val heading = TextStyle(color = ink, fontSize = 15.sp, fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum")
val caption = TextStyle(color = ink, fontSize = 12.sp, fontFeatureSettings = "tnum")

// The whole screen: the map, with the clock and the budget at the top and
// the bar at the bottom. The map goes under the status bar, the cutout
// and the navigation bar. Everything else keeps clear of them. Whatever
// draws a building finds the art in `LocalLots`. On a foldable, what
// floats keeps clear of the fold. See Hinge.kt.
@Composable
fun PlayView(model: PlayModel) {
    CompositionLocalProvider(LocalLots provides model.lots, LocalFold provides rememberFold()) { PlayScreen(model) }
}

@Composable
private fun PlayScreen(model: PlayModel) {
    val session = model.session
    // Step the town for as long as it plays. A new speed starts the wait
    // for the next step again.
    LaunchedEffect(if (session.playing) session.speed else null) { session.play() }
    // A new status comes with every step. Only the balance pill reads it,
    // so nothing else is composed again 20 to 80 times a second.
    val ready by remember(session) { derivedStateOf { session.status != null } }
    // What floats over the map. A stroke that ends there builds nothing.
    val covers = remember { Covers() }
    val density = LocalDensity.current.density
    val sheets = model.sheets
    val partners = model.partners
    val tool = session.tool
    val inspection = model.inspection
    // The card changes at every step while it follows a car; only whether
    // it shows matters here.
    val inspecting by remember(inspection) { derivedStateOf { inspection.showing } }
    // System Back closes the sheet on top. Then it is the tool's Back:
    // drop the pin, then leave the tool. Then it closes the card over the
    // map. Then it leaves the app.
    BackHandler(sheets.shown != null || tool != null || inspecting) {
        if (sheets.shown != null) sheets.close() else if (!session.back()) inspection.back()
    }
    Box(Modifier.fillMaxSize()) {
        // What hides the map from a screen reader sits on a box around it:
        // Compose hands TalkBack the map's own view unless a parent hides it.
        Box(Modifier.fillMaxSize().underAreaPlanner(session).underSheet(sheets)) {
            TownSurface(
                session, partners, inspection, covers::contains, Modifier.fillMaxSize(), layers = model.progress.layers,
                streets = model.streets, study = model.study, bars = { covers.boxes(density) })
            SpokenMap(session, model.study)
        }
        Box(Modifier.fillMaxSize().safeDrawingPadding().underAreaPlanner(session).underSheet(sheets)) {
            // In a short window the open menu takes the room of the level,
            // the balance and the card, which do nothing while it is open.
            val menuFills = menuFills(model)
            // Above the fold of a foldable on a table, the key of a map
            // layer may need more room than there is. It scrolls then, and
            // only then takes drags, which otherwise pan the map.
            val top = foldInsets(FoldPart.TOP)
            val above = top.getBottom(LocalDensity.current) > 0
            val scroll = rememberScrollState()
            if (ready && !session.loading && !menuFills) Column(
                Modifier.floating(top, Alignment.TopCenter)
                    .then(if (above) Modifier.verticalScroll(scroll, enabled = scroll.maxValue > 0) else Modifier),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // The level on the left and the balance on the right. The
                // taller of the two sets the height of both.
                Row(
                    Modifier.align(Alignment.CenterHorizontally).widthIn(max = 420.dp).fillMaxWidth()
                        .padding(start = 10.dp, top = 6.dp, end = 10.dp).height(IntrinsicSize.Min),
                    horizontalArrangement = Arrangement.End,
                ) {
                    BarText {
                        Box(Modifier.weight(1f).fillMaxHeight().padding(end = 4.dp)) {
                            LevelButton(
                                model.progress, { showGoals(model.progress, sheets) },
                                Modifier.covering(covers).shadow(4.dp, CircleShape, ambientColor = ink, spotColor = ink))
                        }
                        TownBalance(
                            session,
                            Modifier.fillMaxHeight().covering(covers)
                                .shadow(4.dp, CircleShape, ambientColor = ink, spotColor = ink))
                    }
                }
                // The next step of a made-up town, under the level.
                BarText {
                    GoalGuideCard(
                        model.progress, sheets,
                        Modifier.align(Alignment.Start).padding(start = 10.dp, top = 6.dp).covering(covers))
                }
                // The key of the map layer, under the balance.
                MapLayerKey(model.progress.layers, inspection, covers, model.study)
            }
            if (session.showsRoadHeights && sheets.shown == null) {
                RoadHeightBar(
                    session,
                    Modifier.floating(foldInsets(FoldPart.BOTTOM), Alignment.CenterEnd).padding(end = 10.dp)
                        .covering(covers))
            }
            Column(
                Modifier.floating(foldInsets(FoldPart.BOTTOM), Alignment.BottomCenter)
                    .padding(start = 8.dp, end = 8.dp, bottom = 6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (session.loading) Spinner()
                // The window of a level, the day report or the commute comparison.
                BarText { ProgressBanner(model.progress, sheets, Modifier.covering(covers)) }
                // The site that the land view shows on the map.
                BarText { LandSiteCard(model, Modifier.covering(covers)) }
                tool?.let { CompositionLocalProvider(LocalCovers provides covers) { partners.of(it).Feedback(it) } }
                // The clock goes on with a tool that does not draw, as on iOS.
                if (ready && tool != null && !session.drawing) {
                    PlaybackControls(
                        session, enabled = !session.loading,
                        Modifier.covering(covers).shadow(5.dp, CircleShape, ambientColor = ink, spotColor = ink)
                            .background(paper, CircleShape))
                }
                if (ready && tool == null && !menuFills) {
                    // The card takes the room the bars leave, so at large
                    // fonts on a short screen it scrolls and the bar stays.
                    // An open menu takes that room first.
                    Box(if (model.menu) Modifier else Modifier.weight(1f, fill = false)) {
                        CompositionLocalProvider(LocalRoadEditSheets provides sheets) {
                            InspectionCards(inspection, Modifier.covering(covers), model.progress.layers)
                        }
                    }
                }
                // The menu takes the room above the bar, over the level and
                // the balance if it needs to, and scrolls what does not fit.
                // So the bar still shows below the fold of a foldable on a
                // table.
                PlayMenu(model, Modifier.weight(1f, fill = false).padding(top = 6.dp).covering(covers))
                // With no town open, the bar still offers the menu and saved games.
                if (ready || (tool == null && !session.loading)) {
                    val shape = RoundedCornerShape(24.dp)
                    val wide = wideBar()
                    Box(
                        Modifier.widthIn(max = if (wide && tool == null && !model.menu) 680.dp else 440.dp).covering(covers)
                            .shadow(5.dp, shape, ambientColor = ink, spotColor = ink).background(paper, shape)
                            .padding(6.dp),
                    ) {
                        BarText {
                            if (tool == null) {
                                PlayBar(model, ready, wide)
                            } else {
                                CompositionLocalProvider(LocalMapLayers provides model.progress.layers) {
                                    ToolBar(session, partners.of(tool), sheets, wide)
                                }
                            }
                        }
                    }
                }
            }
        }
        // Towns & districts covers the map and the bars, under its sheets.
        Box(Modifier.underSheet(sheets)) { AreaCover(model) }
        SheetHost(sheets)
    }
    session.error?.let { message -> Alert(message) { session.error = null } }
}

// Whether the play bar has room for one row, as iOS decides: a phone on
// its side, or a wide screen, with text no larger than normal. A phone on
// its side may be narrower than 600 points with a larger display size,
// but a short window narrower than 480 points, as a phone upright in
// split screen, has no room for the row. Beside the fold of a foldable
// held like a book, only half the screen counts.
@Composable
private fun wideBar(): Boolean {
    val width = barRoomWidth()
    return !fontAboveNormal() && (width >= 600.dp || (windowHeight() < 480.dp && width >= 480.dp))
}

// The bar while the town plays, as on iOS: the tools of Tools.kt, then
// Menu, Undo, Redo and the clock. They share one row when the bar is
// wide, and sit on two rows on a phone held upright. While the menu is
// open, or no town is, only the second row shows.
@Composable
private fun PlayBar(model: PlayModel, ready: Boolean, wide: Boolean) {
    val session = model.session
    val sheets = model.sheets
    val showTools = ready && !model.menu
    // The tools share the row. On a narrow phone at a large font each
    // name shrinks to fit its share, so no tool hides past the edge.
    @Composable
    fun Tools() = Row(
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (button in tools.mapNotNull { it.button }) {
            ToolLabel(
                button.title, button.glyph,
                Modifier.weight(1f, fill = false)
                    .clickable(!session.loading, role = Role.Button) { button.open(session, sheets) }
                    .padding(horizontal = 6.dp))
        }
    }

    // Menu and Layers share what Undo, Redo and the clock leave, so on a
    // narrow phone at a large font their names shrink in place of Layers
    // running past the edge.
    @Composable
    fun Controls(modifier: Modifier) = Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f, fill = false)) { MenuButton(model) }
        if (ready) {
            HistoryButtons(session)
            PlaybackControls(session, enabled = !session.loading, Modifier.padding(horizontal = 4.dp))
            Box(Modifier.weight(1f, fill = false)) { LayerButton(model.progress, sheets) }
        } else {
            SavedGamesButton(model)
        }
    }
    val rule = ink.copy(alpha = 0.16f)
    if (wide) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (showTools) {
                // The tools share the room the controls leave, so the
                // controls show whole on a narrow phone on its side.
                Box(Modifier.weight(1f, fill = false)) { Tools() }
                Box(Modifier.width(1.dp).height(32.dp).background(rule))
            }
            Controls(Modifier.widthIn(min = 300.dp))
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            if (showTools) {
                Tools()
                Box(Modifier.fillMaxWidth().height(1.dp).background(rule))
            }
            Controls(Modifier)
        }
    }
}

// The bar of the open tool: Back or Close, Undo and Redo, then what the
// tool's partner puts there. As on iOS it keeps one row on a wide screen
// and two on a phone, so an edit that turns Redo on never moves it.
@Composable
private fun ToolBar(session: Session, partner: ToolPartner, sheets: Sheets, wide: Boolean) = with(partner) {
    if (wide) {
        Row(Modifier.widthIn(min = 300.dp), verticalAlignment = Alignment.CenterVertically) {
            Navigation(session, sheets)
            Box(Modifier.padding(horizontal = 4.dp).width(1.dp).height(22.dp).background(ink.copy(alpha = 0.16f)))
            Actions(session, sheets)
        }
    } else {
        Column(Modifier.widthIn(min = 300.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) { Navigation(session, sheets) }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { Actions(session, sheets) }
        }
    }
}

// Back or Close at the start of the tool bar. It keeps one size, as on
// iOS, so the row does not move when its words change. `label` takes the
// place of the words and the glyph, as the street tool's "New street".
// A tool turns it off while the whole bar waits, as the clipboard does.
@Composable
fun BackButton(session: Session, label: (@Composable () -> Unit)? = null, enabled: Boolean = true) {
    val back = session.tool?.canGoBack == true
    Box(
        Modifier.size(52.dp, 48.dp).clickable(enabled, role = Role.Button) {
            session.cue(Cue.CLOSE)
            session.back()
        }.alpha(if (enabled) 1f else 0.32f),
        contentAlignment = Alignment.Center,
    ) {
        if (label != null) label() else ToolLabel(if (back) "Back" else "Close", if (back) Glyph.BACK else Glyph.CLOSE)
    }
}

// Close the tool and go back to the play bar.
@Composable
fun DoneButton(session: Session) {
    BasicText(
        "Done",
        Modifier.defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
            .clickable(role = Role.Button) {
                session.cue(Cue.CLOSE)
                session.stopDrawing()
            }.padding(horizontal = 16.dp, vertical = 12.dp),
        style = heading.copy(fontSize = 14.sp))
}

// The hint of the open tool. It changes with every move of the finger,
// so only this is composed again then.
@Composable
fun ToolHint(tool: Tool) {
    tool.hint?.let { HintLine(it) }
}

// The price of a preview, a refusal, or how to use the tool.
@Composable
fun HintLine(hint: Hint, modifier: Modifier = Modifier) {
    BasicText(
        hint.text,
        modifier.widthIn(max = 288.dp).background(paper, CircleShape).padding(horizontal = 12.dp, vertical = 6.dp),
        style = caption.copy(
            color = if (hint.refused) Color(0xFF991F1A) else ink, fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center))
}

// Text in the bars grows with the system font size, up to the size they
// have room for. iOS stops its bars at the same size. A catalogue's footer
// is a bar too, and so are the title, the buttons and the choices of the
// road options, so each still fits on its line.
@Composable
fun BarText(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val capped = Density(density.density, minOf(density.fontScale, BAR_FONT_SCALE))
    CompositionLocalProvider(LocalDensity provides capped, content = content)
}

// The largest font scale of the bars, the iOS xxxLarge.
const val BAR_FONT_SCALE = 1.35f

// Whether the font is past the size the bars stop at, as iOS's
// accessibility sizes are. Screens change their layout from here on.
// Inside BarText it is never true.
@Composable
fun largeFont(): Boolean = LocalDensity.current.fontScale > BAR_FONT_SCALE

// Whether the font is past the normal size. Short names may shrink
// further from here on, and lines that end in dots wrap instead.
@Composable
fun fontAboveNormal(): Boolean = LocalDensity.current.fontScale > 1f

// A town is on its way in.
@Composable
private fun Spinner() = Spinner("Opening the town")

// The same, for anything else that is on its way, read out as `description`.
@Composable
internal fun Spinner(description: String) {
    val turn by rememberInfiniteTransition()
        .animateFloat(0f, 360f, infiniteRepeatable(tween(900, easing = LinearEasing)))
    Box(
        Modifier.background(paper, CircleShape).padding(8.dp).semantics { contentDescription = description },
    ) {
        Canvas(Modifier.size(20.dp)) {
            drawArc(ink, turn, 270f, useCenter = false, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round))
        }
    }
}

// Something went wrong, in the game's own words.
@Composable
private fun Alert(message: String, dismiss: () -> Unit) {
    FoldDialog(dismiss) {
        Column(
            Modifier.background(paper, RoundedCornerShape(20.dp)).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            BasicText("Roadwright", style = heading.copy(fontSize = 17.sp))
            BasicText(message, style = heading.copy(fontWeight = FontWeight.Normal))
            BasicText(
                "OK",
                Modifier.align(Alignment.End).background(sun, CircleShape)
                    .clickable(role = Role.Button, onClick = dismiss).padding(horizontal = 20.dp, vertical = 12.dp),
                style = heading,
            )
        }
    }
}

// The places over the map that float above it, in pixels. A stroke that
// ends over one builds nothing, as iOS finds with its hit test.
class Covers {
    // A state, so that what the map places clear of them moves along.
    private val boxes = mutableStateMapOf<Any, Rect>()

    // Each of them, in points.
    fun boxes(density: Float): List<Bounds> = boxes.values.map {
        Bounds(it.left / density.toDouble(), it.top / density.toDouble(), it.right / density.toDouble(), it.bottom / density.toDouble())
    }

    fun contains(x: Float, y: Float) = boxes.values.any { it.contains(Offset(x, y)) }

    internal fun set(key: Any, box: Rect?) {
        if (box == null) boxes.remove(key) else boxes[key] = box
    }
}

// The covers of the screen, for a tool's feedback that takes touches.
val LocalCovers = staticCompositionLocalOf { Covers() }

// This floats over the map. It stops counting when it leaves the screen.
fun Modifier.covering(covers: Covers): Modifier = this then CoveringElement(covers)

private data class CoveringElement(val covers: Covers) : ModifierNodeElement<CoveringNode>() {
    override fun create() = CoveringNode(covers)

    override fun update(node: CoveringNode) {
        node.covers.set(node, null)
        node.covers = covers
    }

    override fun InspectorInfo.inspectableProperties() {
        name = "covering"
    }
}

private class CoveringNode(var covers: Covers) : Modifier.Node(), GlobalPositionAwareModifierNode {
    override fun onGloballyPositioned(coordinates: LayoutCoordinates) {
        covers.set(this, coordinates.boundsInWindow())
    }

    override fun onDetach() {
        covers.set(this, null)
    }
}
