package com.playroadwright.shared

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.PlayModel
import com.playroadwright.areas.AreaGlyphs
import com.playroadwright.areas.openAreas
import com.playroadwright.caption
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.towns.Slot
import com.playroadwright.heading
import com.playroadwright.help.HELP
import com.playroadwright.help.showHelp
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.progression.showOverview
import com.playroadwright.settings.showSettings
import com.playroadwright.towns.Body
import com.playroadwright.towns.CHEVRON
import com.playroadwright.towns.FOLDER
import com.playroadwright.towns.GEAR
import com.playroadwright.towns.Headline
import com.playroadwright.towns.MENU
import com.playroadwright.towns.PracticeButton
import com.playroadwright.towns.SandboxButton
import com.playroadwright.towns.showTowns
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.merge

// The Menu button at the start of the play bar. It turns into Close while
// the menu is open, and waits while a town loads, as on iOS. Its words
// are its name: with the words as a child, Android would hear a plain
// view and not a button. Its name says whether the menu is open, so it
// has no selected state, which TalkBack would read as a checkbox.
@Composable
fun MenuButton(model: PlayModel) {
    val open = model.menu
    val title = if (open) "Close" else "Menu"
    ToolLabel(
        title, if (open) Glyph.CLOSE else Glyph.MENU,
        Modifier.clickable(!model.session.loading, role = Role.Button) {
            model.session.cue(if (open) Cue.CLOSE else Cue.TOOL)
            model.menu = !open
        }.clearAndSetSemantics { contentDescription = title }.padding(horizontal = 6.dp),
        selected = open)
}

// In place of Undo, Redo and the clock while no town is open, as when
// the last town would not open.
@Composable
fun SavedGamesButton(model: PlayModel) {
    BasicText(
        "Saved games",
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) { showTowns(model) }
            .padding(horizontal = 12.dp, vertical = 12.dp),
        style = heading)
}

// The menu above the play bar, as on iOS: the town, saved games,
// settings and help, then practice. Add a row with one `MenuRow` line where it
// belongs. It closes when a tool opens, a town starts to load or a card
// opens, and with system Back. In a short window it takes the room of
// the level, the balance and the card, and scrolls what does not fit. A
// phone on its side puts practice in a second column, so the whole menu
// shows at once.
@Composable
fun PlayMenu(model: PlayModel, modifier: Modifier = Modifier) {
    val session = model.session
    LaunchedEffect(session.tool, session.loading) {
        if (session.tool != null || session.loading) model.menu = false
    }
    if (!model.menu || session.tool != null) return
    BackHandler(model.sheets.shown == null) { model.menu = false }
    // A new card, from a tap on the map or a letter, closes the menu so
    // the card shows, as a letter does on iOS. A card left open from
    // before the menu does not.
    val inspection = model.inspection
    LaunchedEffect(inspection) {
        merge(
            snapshotFlow { inspection.inspector.request }.drop(1).filterNotNull(),
            snapshotFlow { inspection.letters.reading }.drop(1).filterNotNull(),
        ).collect { model.menu = false }
    }
    val town = session.map != null
    // The saved game that practice starts from.
    val practice = session.slots.firstOrNull()?.takeIf { town }
    val columns = practice != null && menuFills(model) && windowWidth() >= 600.dp

    @Composable
    fun Places() {
        if (town) {
            // A step the overview takes leads to the map, so the menu closes
            // then, as on iOS.
            MenuRow(model, "Town overview", ProgressGlyphs.CHART) {
                showOverview(model.progress, model.sheets, leaving = { model.menu = false })
            }
            MenuRow(model, "Towns & districts", AreaGlyphs.MAP, hint = "Compare jobs, markets and visits") { openAreas(model) }
            MenuRow(model, "Fit town", Glyph.SCOPE) {
                session.fitTown()
                model.menu = false
            }
            Divider()
        }
        if (!session.sandbox) MenuRow(model, "Saved games", Glyph.FOLDER) { showTowns(model) }
        MenuRow(model, "Settings", Glyph.GEAR) { showSettings(model) }
        MenuRow(model, "Help", Glyph.HELP) { showHelp(model) }
    }

    @Composable
    fun Practice(slot: Slot) {
        Headline("Practice", Modifier.padding(top = 6.dp))
        if (!session.sandbox) {
            PracticeButton(model, back = model.sheets::close)
            Body("Keep this layout and practice in a separate autosave.", faint = true)
        }
        Body("Sandbox changes are discarded when you leave.", Modifier.padding(top = 6.dp), faint = true)
        SandboxButton(model, slot, exiting = session.sandbox, Modifier.padding(top = 4.dp))
    }

    val spaced = Arrangement.spacedBy(4.dp)
    Column(
        modifier.widthIn(max = if (columns) 680.dp else 440.dp).fillMaxWidth().heightIn(max = 496.dp)
            .background(paper, RoundedCornerShape(24.dp)).verticalScroll(rememberScrollState()).padding(12.dp),
        verticalArrangement = spaced,
    ) {
        if (columns && practice != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Column(Modifier.weight(1f), verticalArrangement = spaced) { Places() }
                Column(Modifier.weight(1f), verticalArrangement = spaced) { Practice(practice) }
            }
        } else {
            Places()
            if (practice != null) {
                Divider()
                Practice(practice)
            }
        }
    }
}

// One row of the menu: a glyph, its name and a hint below, and a chevron.
@Composable
fun MenuRow(model: PlayModel, title: String, glyph: Glyph, hint: String? = null, action: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
            model.session.cue(Cue.TOOL)
            action()
        },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, Modifier.width(32.dp))
        Column(Modifier.weight(1f)) {
            BasicText(title, style = heading.copy(fontSize = 17.sp))
            hint?.let { BasicText(it, style = caption) }
        }
        GlyphImage(Glyph.CHEVRON, size = 14.dp, colour = ink.copy(alpha = 0.5f))
    }
}

// Whether the open menu fills a short window, where it takes the room of
// the level, the balance and the card.
@Composable
fun menuFills(model: PlayModel) = model.menu && windowHeight() < 480.dp
