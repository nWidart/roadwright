package com.playroadwright

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Slot
import com.playroadwright.game.Source
import com.playroadwright.game.containsName
import com.playroadwright.game.suggestedName

// What the current town's card offers beyond Resume: an all-tools copy,
// a named copy and the sandbox. Ported from the iOS SaveActions.
@Composable
fun TownSaveActions(model: PlayModel, slot: Slot) {
    val session = model.session
    var naming by remember { mutableStateOf(false) }
    // The name of the copy just saved, as iOS notes it.
    var copied by remember { mutableStateOf<String?>(null) }
    var count by remember { mutableIntStateOf(session.slots.size) }
    LaunchedEffect(session.slots) {
        val slots = session.slots
        // Only a named copy adds a slot while this town stays open.
        copied = if (slots.size > count && slots.firstOrNull()?.id == slot.id) slots.getOrNull(1)?.title else null
        count = slots.size
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PracticeButton(model, back = { showTowns(model) })
        Body("Practice in a separate autosave with this layout. Free roads and buses are optional. Sandbox starts fresh and saves nothing.")
        CapsuleRow { modifier ->
            CapsuleAction("Save a copy", modifier, Glyph.COPIES, primary = false) { naming = true }
            SandboxButton(model, slot, exiting = false, modifier)
        }
        copied?.let { Body("Saved “$it” below. Autosave stays here.") }
    }
    if (naming) {
        NameDialog(
            "Save a named copy", "Choose a unique name up to 48 characters. Autosave will continue in “${slot.title}”.",
            session.slots.suggestedName(slot.title, copy = true), "Save copy",
            valid = { fitsTown(it) && !session.slots.containsName(it) },
            dismiss = { naming = false }, save = session::saveCopy)
    }
}

// Opens the sheet for an all-tools copy of the open town. `back` runs on
// Cancel: the library comes back, or the sheet closes over the menu.
@Composable
fun PracticeButton(model: PlayModel, back: () -> Unit, modifier: Modifier = Modifier) {
    val session = model.session
    val original = session.slots.firstOrNull() ?: return
    if (session.sandbox) return
    CapsuleAction("All-tools copy", modifier.fillMaxWidth(), Glyph.HAMMER) {
        val name = session.slots.suggestedName(original.title, copy = true)
        model.sheets.show(tall = true) { PracticeSheet(model, original, name, back) }
    }
}

@Composable
private fun PracticeSheet(model: PlayModel, original: Slot, suggested: String, back: () -> Unit) {
    val session = model.session
    var name by rememberSaveable { mutableStateOf(suggested) }
    var freeBuild by rememberSaveable { mutableStateOf(true) }
    val title = name.trim()
    val valid = fitsTown(title) && !session.slots.containsName(title)
    Column(Modifier.fillMaxWidth()) {
        SheetTitle("All-tools copy", back = "Cancel" to back)
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Headline("Copy name")
            TextInput(name, { name = it }, "Copy name", Modifier.catalogueCard(false))
            Body(
                "Choose a unique name up to 48 characters. The copy autosaves on this device. Open “${original.title}” from your saved games to return.",
                faint = true)
            Headline("All tools, all tiles, unlimited buildings", Modifier.padding(top = 12.dp))
            Toggle("Free roads and buses", freeBuild) { freeBuild = it }
            Body(
                if (freeBuild) {
                    "No missions or daily earnings. You can turn Free build off in the town overview."
                } else {
                    "Roads and buses cost money. You keep your budget and daily earnings. Missions are off."
                },
                faint = true)
            CapsuleAction("Create and open copy", Modifier.fillMaxWidth().padding(top = 12.dp), enabled = valid && !session.loading) {
                openTown(model, Source.AllTools(title, freeBuild))
            }
        }
    }
}

// Start the sandbox, or leave it, after the player confirms.
@Composable
fun SandboxButton(model: PlayModel, slot: Slot, exiting: Boolean, modifier: Modifier = Modifier) {
    var confirming by remember { mutableStateOf(false) }
    CapsuleAction(
        if (exiting) "Exit sandbox" else "Start sandbox", modifier.fillMaxWidth(),
        if (exiting) Glyph.LEAVE else Glyph.HAMMER, primary = exiting,
    ) { confirming = true }
    if (!confirming) return
    val dismiss = { confirming = false }
    if (exiting) {
        TownDialog("Leave the sandbox?", dismiss, "Discard everything in this sandbox and return to “${slot.title}”.") {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Exit sandbox", destructive = true) {
                dismiss()
                openTown(model, Source.ExitSandbox)
            }
        }
    } else {
        TownDialog(
            "Start a sandbox?", dismiss,
            "Save “${slot.title}” and restart its map with all tools, unlimited buildings and free roads and buses. No missions or earnings. Choose Exit sandbox or quit the app to discard changes and return to “${slot.title}”.",
        ) {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Start sandbox", primary = true) {
                dismiss()
                openTown(model, Source.Sandbox)
            }
        }
    }
}
