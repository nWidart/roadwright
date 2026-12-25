package com.playroadwright.settings

import android.content.ActivityNotFoundException
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.playroadwright.PlayModel
import com.playroadwright.cloud.cloudSettings
import com.playroadwright.feedback.FeedbackSettings
import com.playroadwright.game.progression.Progress
import com.playroadwright.shared.PRIVACY_POLICY
import com.playroadwright.shared.PageRow
import com.playroadwright.shared.catalogueCard
import com.playroadwright.shared.customTab
import com.playroadwright.towns.Body
import com.playroadwright.towns.SheetTitle
import com.playroadwright.towns.Title
import com.playroadwright.towns.Toggle

// One part of the settings sheet: a heading and its controls, as in the
// iOS sheet. Sound comes first, then the cloud, the open town and privacy.
class SettingsSection(
    val title: String, val shows: (PlayModel) -> Boolean = { true }, val content: @Composable (PlayModel) -> Unit,
)

val settingsSections: List<SettingsSection> = listOf(
    SettingsSection("Sound & haptics") { FeedbackSettings(it.feedback, it.sheets) },
    cloudSettings,
    SettingsSection("This town", shows = { it.progress.hasFreeBuild }) { FreeBuildSetting(it.progress) },
    SettingsSection("Privacy") { PrivacySetting() },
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
            for (section in settingsSections) if (section.shows(model)) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Title(section.title, size = 20)
                    section.content(model)
                }
            }
        }
    }
}

// Signed out too, since the policy covers every player.
@Composable
private fun PrivacySetting() {
    val context = LocalContext.current
    Column(Modifier.catalogueCard(false).padding(horizontal = 16.dp, vertical = 4.dp)) {
        PageRow("Privacy policy") {
            // A device can lack a browser. The policy is on the store page too.
            try {
                context.startActivity(customTab(PRIVACY_POLICY))
            } catch (_: ActivityNotFoundException) {
            }
        }
    }
}

// The switch follows the town, which changes with every step.
@Composable
private fun FreeBuildSetting(progress: Progress) {
    val session = progress.session
    val on by remember(session) { derivedStateOf { session.status?.freeBuild == true } }
    Column(Modifier.catalogueCard(false).padding(horizontal = 16.dp, vertical = 4.dp)) {
        Toggle("Free build", on, progress::setFreeBuild)
    }
    Body("Free roads and buses, but no daily pay.", faint = true)
}
