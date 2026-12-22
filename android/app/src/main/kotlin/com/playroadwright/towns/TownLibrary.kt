package com.playroadwright.towns

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.PlayModel
import com.playroadwright.caption
import com.playroadwright.cloud.BackupControl
import com.playroadwright.cloud.CloudAccount
import com.playroadwright.cloud.CloudLibrary
import com.playroadwright.cloud.CloudRefresh
import com.playroadwright.cloud.CloudTownsEffects
import com.playroadwright.cloud.TownPage
import com.playroadwright.cloud.TownPagePicker
import com.playroadwright.game.Source
import com.playroadwright.game.accounts.budgetLabel
import com.playroadwright.game.towns.Slot
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.campaign
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.catalogueCard
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.withIndex
import uniffi.roadwright_native.TownFileNotes
import uniffi.roadwright_native.townFileNotes

// Saved games: the towns on this device. The current town, with Resume,
// Save, export, rename, copies and practice, then every other town to
// open, export or delete. New game and Import add a town. In a sandbox
// it only offers the way out. While signed in, it also shows the cloud
// saves. Ported from the iOS TownLibrary.
fun showTowns(model: PlayModel, page: TownPage = TownPage.DEVICE) = model.sheets.show(tall = true) { TownLibrary(model, page) }

// Open another town, or go into or out of the sandbox. The sheet and the
// menu close, as on iOS.
fun openTown(model: PlayModel, source: Source) {
    model.sheets.close()
    model.menu = false
    model.session.load(source)
}

@Composable
private fun TownLibrary(model: PlayModel, start: TownPage) {
    val session = model.session
    var newGame by rememberSaveable { mutableStateOf(false) }
    var page by rememberSaveable { mutableStateOf(start) }
    // Something went wrong: show it over the map, as iOS does.
    LaunchedEffect(session.error) { if (session.error != null) model.sheets.close() }
    CloudTownsEffects(model) { page = it }
    LaunchedEffect(Unit) { model.pictures.take() }
    LaunchedEffect(session.slots) { model.pictures.follow(session.slots) }
    Column(Modifier.fillMaxWidth()) {
        if (newGame) {
            SheetTitle("New game", back = "Towns" to { newGame = false })
            NewGame(session.slots) { openTown(model, it) }
        } else {
            val user = model.cloud.user?.takeIf { !session.sandbox }
            Box {
                SheetTitle("Towns", done = model.sheets::close)
                if (user != null) CloudRefresh(model, Modifier.align(Alignment.CenterStart).padding(start = 8.dp))
            }
            if (user != null) TownPagePicker(page) { page = it }
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                val current = session.slots.firstOrNull()?.takeIf { session.map != null }
                if (session.sandbox && current != null) {
                    Title("Sandbox")
                    Body("Nothing here is saved or backed up. Exit to return to “${current.title}”.")
                    SandboxButton(model, current, exiting = true)
                } else if (page == TownPage.CLOUD && user != null) {
                    CloudLibrary(model, user)
                } else {
                    Library(model, current) { newGame = true }
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.Library(model: PlayModel, current: Slot?, newGame: () -> Unit) {
    val session = model.session
    val files = LocalTownFiles.current
    val signedIn = model.cloud.user != null
    if (current != null) ActiveTown(model, current)
    if (!signedIn) CloudAccount(model) else model.cloud.notice?.let { Body(it) }
    CapsuleRow { modifier ->
        CapsuleAction("New game", modifier, Glyph.PLUS, action = newGame)
        val label = if (signedIn) "Upload file" else "Import"
        CapsuleAction(label, modifier, Glyph.RECEIVE, primary = false, name = if (signedIn) null else "Import web town") {
            model.sheets.close()
            files.import()
        }
    }
    val others = session.slots.drop(if (current == null) 0 else 1)
    if (others.isNotEmpty()) {
        Headline("On this device", Modifier.padding(top = 8.dp))
        if (current == null) Body("If a town won’t open, use its share button to recover the original file.")
        for (slot in others) key(slot.id) { SavedTown(model, slot) }
    } else if (!signedIn) {
        Body("New games and imports are saved separately on this device.", faint = true)
    }
}

@Composable
private fun ActiveTown(model: PlayModel, slot: Slot) {
    val session = model.session
    // The status changes with every step. Only this line reads it, and
    // only when its words change.
    val summary by remember(session) {
        derivedStateOf { session.status?.let { "${it.people} people · ${it.clock} · ${it.budgetLabel}" } }
    }
    val line = summary ?: return
    val facts = townFacts(model, slot)
    var renaming by rememberSaveable { mutableStateOf(false) }
    // The open town plays the campaign, or has every building with missions off.
    val campaign by produceState<Boolean?>(null, session.map) { value = session.campaign() }
    Column(
        Modifier.fillMaxWidth().catalogueCard(false).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(Glyph.SAVED, size = 16.dp)
            BasicText("Current town", Modifier.padding(start = 6.dp).weight(1f), style = heading.copy(fontSize = 14.sp))
            GlyphButton(Glyph.PENCIL, "Rename town") { renaming = true }
        }
        Pictured(model.pictures, slot) {
            TownTitle(slot)
            campaign?.let {
                Body(if (it) "Campaign · Missions and tool unlocks" else "Unlimited buildings · Missions off")
            }
        }
        Body(line)
        facts?.let { Body("${it.size} on this device", faint = true) }
        Row(Modifier.padding(top = 5.dp), verticalAlignment = Alignment.CenterVertically) {
            CapsuleAction("Resume", Modifier.weight(1f), Glyph.PLAY, primary = false) {
                model.menu = false
                model.sheets.close()
            }
            GlyphButton(if (session.saved) Glyph.SAVED else Glyph.TRAY, if (session.saved) "Saved" else "Save") {
                session.save()
            }
            ShareButton(slot)
        }
        TownSaveActions(model, slot)
        BackupControl(model, slot)
    }
    if (renaming) {
        NameDialog(
            "Rename town", "Up to 48 characters. Some symbols count twice.", slot.title, "Save",
            valid = { Town.fits(it) }, dismiss = { renaming = false }, save = session::rename)
    }
}

@Composable
private fun SavedTown(model: PlayModel, slot: Slot) {
    val session = model.session
    var deleting by rememberSaveable(slot.id) { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().catalogueCard(false)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Pictured(
                model.pictures, slot,
                Modifier.weight(1f).defaultMinSize(minHeight = 50.dp)
                    .clickable(onClickLabel = "Open this town", role = Role.Button) { openTown(model, Source.Open(slot.id)) }
                    .padding(start = 12.dp, top = 12.dp, bottom = 12.dp),
            ) {
                TownTitle(slot)
                townFacts(model, slot)?.let {
                    BasicText(if (it.people.isEmpty()) it.size else "${it.people} · ${it.size}", style = caption)
                }
                slot.created?.let {
                    BasicText(dates.format(it.atZone(ZoneId.systemDefault())), style = caption.copy(color = ink.copy(alpha = 0.72f)))
                }
            }
            ShareButton(slot)
            if (slot.id != session.slots.firstOrNull()?.id) {
                GlyphButton(Glyph.TRASH, "Delete ${slot.title} from this device", Modifier.padding(end = 8.dp), danger) {
                    deleting = true
                }
            }
        }
        BackupControl(model, slot, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp))
    }
    if (deleting) {
        val dismiss = { deleting = false }
        TownDialog(
            "Delete “${slot.title}” from this device?", dismiss,
            "This cannot be undone. Changes that haven’t backed up will be lost. Cloud versions stay available. Export first to keep a copy.",
        ) {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Delete local save", destructive = true) {
                dismiss()
                session.deleteLocal(slot)
            }
        }
    }
}

// What the file of a town says, without the people of a file too large to
// read. The open town is read again after each save, and another one only
// when it has a new file. The last answer shows until the next one is here,
// even while the town plays on.
@Composable
private fun townFacts(model: PlayModel, slot: Slot): TownFileNotes? {
    val session = model.session
    val open = slot.id == session.slots.firstOrNull()?.id
    val notes by produceState<TownFileNotes?>(null, slot.file, open) {
        suspend fun read() {
            val facts = session.facts(slot) ?: return
            val notes = townFileNotes(facts.people, facts.bytes.toULong())
            value = if (facts.read) notes else notes.copy(people = "")
        }
        if (!open) return@produceState read()
        snapshotFlow { session.saved }.withIndex().filter { (i, saved) -> i == 0 || saved }.conflate().collect { read() }
    }
    return notes
}

internal val dates = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT)

// Export a town: save it as a file for the web game, or send it to
// another app. iOS offers both from one share button.
@Composable
private fun ShareButton(slot: Slot) {
    val files = LocalTownFiles.current
    var asking by rememberSaveable(slot.id) { mutableStateOf(false) }
    GlyphButton(Glyph.SEND, "Export ${slot.title}") { asking = true }
    if (asking) {
        val dismiss = { asking = false }
        TownDialog("Export “${slot.title}”", dismiss, "Save a town file that the web game opens, or send it to another app.") {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Send") {
                dismiss()
                files.export(slot, true)
            }
            DialogButton("Save file", primary = true) {
                dismiss()
                files.export(slot, false)
            }
        }
    }
}

@Composable
private fun TownTitle(slot: Slot) {
    Title(slot.title, size = 20)
    slot.mapTitle?.takeIf { it != slot.title }?.let { Body(it, faint = true) }
}

// The top of a town sheet: its title in the middle, Done at the end, and
// the way back at the start when there is one. System Back takes that way
// too, as it does on iOS, where the sheet sits over the one it came from.
// Its text stops growing where the bars do, as an iOS navigation bar's,
// so the title and its buttons keep to one line. A title too long for the
// middle moves over into the room the buttons leave, then shrinks, so it
// never runs under them.
@Composable
fun SheetTitle(title: String, back: Pair<String, () -> Unit>? = null, done: (() -> Unit)? = null) = BarText {
    BackHandler(back != null) { back?.second?.invoke() }
    Layout(
        content = {
            Box {
                back?.let { (label, action) ->
                    Row(
                        Modifier.defaultMinSize(minHeight = 48.dp)
                            .clickable(role = Role.Button, onClick = action).padding(end = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        GlyphImage(Glyph.BACK, size = 18.dp)
                        BasicText(label, style = heading.copy(fontSize = 16.sp, fontWeight = FontWeight.Normal))
                    }
                }
            }
            BasicText(
                title, Modifier.semantics { heading() }, style = heading.copy(fontSize = 17.sp), maxLines = 1,
                overflow = TextOverflow.Ellipsis, autoSize = TextAutoSize.StepBased(17.sp * 0.7f, 17.sp))
            Box {
                done?.let {
                    BasicText(
                        "Done",
                        Modifier.defaultMinSize(minHeight = 48.dp)
                            .clickable(role = Role.Button, onClick = it).padding(horizontal = 10.dp, vertical = 14.dp),
                        style = heading.copy(fontSize = 16.sp))
                }
            }
        },
        modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(horizontal = 8.dp),
    ) { (backButton, titleText, doneButton), constraints ->
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val start = backButton.measure(loose)
        val end = doneButton.measure(loose.copy(maxWidth = (loose.maxWidth - start.width).coerceAtLeast(0)))
        val width = constraints.maxWidth
        val room = (width - start.width - end.width).coerceAtLeast(0)
        val text = titleText.measure(loose.copy(maxWidth = minOf(room, 220.dp.roundToPx())))
        val height = maxOf(constraints.minHeight, start.height, text.height, end.height)
        layout(width, height) {
            start.place(0, (height - start.height) / 2)
            end.place(width - end.width, (height - end.height) / 2)
            val middle = (width - text.width) / 2
            val clear = middle >= start.width && middle + text.width <= width - end.width
            val x = if (clear) middle else start.width + (room - text.width) / 2
            text.place(x, (height - text.height) / 2)
        }
    }
}

@Composable
fun Title(text: String, modifier: Modifier = Modifier, size: Int = 22) {
    BasicText(text, modifier.semantics { heading() }, style = heading.copy(fontSize = size.sp))
}

@Composable
fun Headline(text: String, modifier: Modifier = Modifier) = Title(text, modifier, size = 17)

@Composable
fun Body(text: String, modifier: Modifier = Modifier, faint: Boolean = false, colour: Color = ink) {
    BasicText(
        text, modifier,
        style = heading.copy(fontSize = 15.sp, fontWeight = FontWeight.Normal, color = if (faint) colour.copy(alpha = 0.75f) else colour))
}
