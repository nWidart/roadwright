package com.playroadwright.settings

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.PlayModel
import com.playroadwright.cloud.cloudSettings
import com.playroadwright.feedback.FeedbackSettings
import com.playroadwright.towns.Body
import com.playroadwright.towns.SheetTitle
import com.playroadwright.towns.Title

// One part of the settings sheet: a heading and its controls, as in the
// iOS sheet. Sound comes first, then the cloud.
class SettingsSection(val title: String, val content: @Composable (PlayModel) -> Unit)

val settingsSections: List<SettingsSection> = listOf(
    SettingsSection("Sound & haptics") { FeedbackSettings(it.feedback, it.sheets) },
    cloudSettings,
)

// The sheet keeps its scroll here, so a page it opens in its place, such
// as "Volume & music", comes back to where the settings were.
fun showSettings(model: PlayModel) {
    val scroll = ScrollState(0)
    model.sheets.show("Settings") { GameSettings(model, scroll) }
}

// Settings, from Menu. Ported from the iOS GameSettings.
@Composable
private fun GameSettings(model: PlayModel, scroll: ScrollState) {
    Column(Modifier.fillMaxWidth()) {
        SheetTitle("Settings", done = model.sheets::close)
        Column(
            Modifier.weight(1f, fill = false).widthIn(max = 560.dp).verticalScroll(scroll).padding(18.dp),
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
