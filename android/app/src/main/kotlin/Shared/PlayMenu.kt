package com.playroadwright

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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.Cue

// The Menu button at the start of the play bar. It turns into Close while
// the menu is open, and waits while a town loads, as on iOS. Its words
// are its name: with the words as a child, Android would hear a plain
// view and not a button.
@Composable
fun MenuButton(model: PlayModel) {
    val open = model.menu
    val title = if (open) "Close" else "Menu"
    ToolLabel(
        title, if (open) Glyph.CLOSE else Glyph.MENU,
        Modifier.clickable(!model.session.loading, role = Role.Button) {
            model.session.cue(if (open) Cue.CLOSE else Cue.TOOL)
            model.menu = !open
        }.clearAndSetSemantics {
            contentDescription = title
            selected = open
        }.padding(horizontal = 6.dp),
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

// The menu above the play bar, as on iOS: the town, saved games and
// settings, then practice. Add a row with one `MenuRow` line where it
// belongs. It closes when a tool opens or a town starts to load, and
// with system Back.
@Composable
fun PlayMenu(model: PlayModel, modifier: Modifier = Modifier) {
    val session = model.session
    LaunchedEffect(session.tool, session.loading) {
        if (session.tool != null || session.loading) model.menu = false
    }
    if (!model.menu || session.tool != null) return
    BackHandler(model.sheets.shown == null) { model.menu = false }
    val town = session.map != null
    val slot = session.slots.firstOrNull()
    Column(
        modifier.widthIn(max = 440.dp).fillMaxWidth().heightIn(max = if (windowHeight() < 480.dp) 160.dp else 496.dp)
            .background(paper, RoundedCornerShape(24.dp)).verticalScroll(rememberScrollState()).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        if (town) {
            // A step the overview takes leads to the map, so the menu closes
            // then, as on iOS.
            MenuRow(model, "Town overview", ProgressGlyphs.CHART) {
                showOverview(model.progress, model.sheets, leaving = { model.menu = false })
            }
            MenuRow(model, "Towns & districts", AreaGlyphs.MAP, hint = "Compare jobs, markets and visits") { openAreas(model) }
            MenuRow(model, "Fit town", Glyph.SCOPE) {
                session.camera = null
                session.save()
                model.menu = false
            }
            Divider()
        }
        if (!session.sandbox) MenuRow(model, "Saved games", Glyph.FOLDER) { showTowns(model) }
        // The sound track adds the first section.
        if (settingsSections.isNotEmpty()) MenuRow(model, "Settings", Glyph.GEAR) { showSettings(model) }
        if (town && slot != null) {
            Divider()
            Headline("Practice", Modifier.padding(top = 6.dp))
            if (!session.sandbox) {
                PracticeButton(model, back = model.sheets::close)
                Body("Keep this layout and practice in a separate autosave.", faint = true)
            }
            Body("Sandbox changes are discarded when you leave.", Modifier.padding(top = 6.dp), faint = true)
            SandboxButton(model, slot, exiting = session.sandbox, Modifier.padding(top = 4.dp))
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
