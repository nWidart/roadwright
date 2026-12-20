package com.playroadwright

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

// One part of the settings sheet: a heading and its controls. The iOS
// sheet has "Cloud saves" and "Sound & haptics". Each comes with the
// track that ports it: add it to `settingsSections`.
class SettingsSection(val title: String, val content: @Composable (PlayModel) -> Unit)

val settingsSections: List<SettingsSection> = listOf()

fun showSettings(model: PlayModel) = model.sheets.show { GameSettings(model) }

// Settings, from Menu. Ported from the iOS GameSettings.
@Composable
private fun GameSettings(model: PlayModel) {
    Column(Modifier.fillMaxWidth()) {
        SheetTitle("Settings", done = model.sheets::close)
        Column(
            Modifier.weight(1f, fill = false).widthIn(max = 560.dp).verticalScroll(rememberScrollState()).padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            if (model.session.sandbox) {
                Body("Sandbox changes are never saved. Choose Exit sandbox to return to your saved game.")
            }
            for (section in settingsSections) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Title(section.title, size = 20)
                    section.content(model)
                }
            }
        }
    }
}
