package com.playroadwright.cloud

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.playroadwright.PlayModel
import com.playroadwright.R
import com.playroadwright.game.cloud.CloudGame
import com.playroadwright.game.cloud.CloudTown
import com.playroadwright.game.cloud.Login
import com.playroadwright.game.towns.Slot
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.paper
import com.playroadwright.settings.SettingsSection
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.catalogueCard
import com.playroadwright.towns.Body
import com.playroadwright.towns.CHEVRON
import com.playroadwright.towns.CapsuleAction
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.Headline
import com.playroadwright.towns.Title
import com.playroadwright.towns.TownDialog
import com.playroadwright.towns.dates
import com.playroadwright.towns.showTowns
import java.time.OffsetDateTime
import java.time.ZoneId
import kotlinx.coroutines.flow.drop

// The two pages of Towns while signed in. Ported from the iOS TownLibrary.
enum class TownPage { DEVICE, CLOUD }

// The cloud part of the settings sheet, as in the iOS GameSettings.
// Cloud saves opens Towns on its cloud page, except in a sandbox.
val cloudSettings = SettingsSection("Cloud saves") { model ->
    CloudAccount(model, openCloud = if (model.session.sandbox) null else ({ showTowns(model, TownPage.CLOUD) }))
}

// What Towns does with the cloud as it opens, and when the account
// changes: sync, and show the page of the account there is now.
@Composable
fun CloudTownsEffects(model: PlayModel, choose: (TownPage) -> Unit) {
    val cloud = model.cloud
    val show by rememberUpdatedState(choose)
    LaunchedEffect(Unit) {
        if (!model.session.sandbox) cloud.sync(model.session)
        snapshotFlow { cloud.user?.id }.drop(1).collect { show(if (it == null) TownPage.DEVICE else TownPage.CLOUD) }
    }
}

// The button at the start of the Towns title that syncs now.
@Composable
fun CloudRefresh(model: PlayModel, modifier: Modifier = Modifier) {
    val cloud = model.cloud
    Box(
        modifier.size(48.dp).clickable(!cloud.busy, role = Role.Button) { cloud.sync(model.session) }
            .alpha(if (cloud.busy) 0.45f else 1f).semantics { contentDescription = "Sync now" },
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(Glyph.CLOUD_SYNC)
    }
}

// On device and Cloud saves, side by side, as the iOS segmented picker.
@Composable
fun TownPagePicker(page: TownPage, choose: (TownPage) -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 8.dp)
            .background(ink.copy(alpha = 0.07f), CircleShape).padding(3.dp),
    ) {
        for ((value, title) in listOf(TownPage.DEVICE to "On device", TownPage.CLOUD to "Cloud saves")) {
            val selected = page == value
            BasicText(
                title,
                Modifier.weight(1f).defaultMinSize(minHeight = 40.dp)
                    .background(if (selected) paper else Color.Transparent, CircleShape)
                    .clickable(role = Role.Tab) { choose(value) }
                    .semantics { this.selected = selected }
                    .padding(vertical = 10.dp),
                style = heading.copy(textAlign = TextAlign.Center),
                maxLines = 1,
            )
        }
    }
}

// The Google button and the account, for Settings and Towns. `openCloud`
// shows a row that opens the cloud page.
@Composable
fun CloudAccount(model: PlayModel, openCloud: (() -> Unit)? = null) {
    val cloud = model.cloud
    var signingOut by rememberSaveable { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth().catalogueCard(false).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        val user = cloud.user
        if (user != null) {
            @Composable
            fun SignOut() = BasicText(
                "Sign out",
                Modifier.defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button) { signingOut = true }
                    .padding(horizontal = 8.dp, vertical = 14.dp),
                style = heading.copy(fontWeight = FontWeight.Normal))
            // Past the font size the bars stop at, the address wraps whole
            // and Sign out goes below it. Otherwise it keeps to one line,
            // cut in the middle, as on iOS.
            val large = largeFont()
            Row(verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(Glyph.CLOUD_ACCOUNT, size = 18.dp)
                BasicText(
                    user.email ?: "Signed in", Modifier.padding(start = 6.dp).weight(1f),
                    style = heading, maxLines = if (large) Int.MAX_VALUE else 1,
                    overflow = if (large) TextOverflow.Clip else TextOverflow.MiddleEllipsis)
                if (!large) SignOut()
            }
            if (large) SignOut()
            openCloud?.let { AccountRow("Cloud saves", Glyph.CLOUD_DOWNLOAD, it) }
            Body("New towns back up automatically. Choose Upload in Towns for older saves.", faint = true)
            // Google Play asks for a way to delete the account from the app.
            // The player signed in through a browser, so one can open this.
            val context = LocalContext.current
            AccountRow("Delete account") { context.startActivity(customTab(DELETE_ACCOUNT)) }
        } else if (cloud.canSignIn) {
            GoogleButton(model)
            Body("Sign-in is optional. Towns save on this device. Sign in to back up new games or upload existing towns.")
        }
        if (cloud.busy) CloudSpinner()
        cloud.notice?.let { BasicText(it, style = heading) }
    }
    if (signingOut) {
        val dismiss = { signingOut = false }
        TownDialog(
            "Sign out on this device?", dismiss,
            "Local towns stay visible on this device. Cloud backups stay in your account.",
        ) {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Sign out", primary = true) {
                dismiss()
                cloud.signOut()
            }
        }
    }
}

private const val DELETE_ACCOUNT = "https://playroadwright.com/delete-account/"

// A row of the account card that opens another page.
@Composable
private fun AccountRow(title: String, glyph: Glyph? = null, open: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button, onClick = open),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        glyph?.let { GlyphImage(it, Modifier.padding(end = 6.dp), size = 18.dp) }
        BasicText(title, Modifier.weight(1f), style = heading)
        GlyphImage(Glyph.CHEVRON, size = 14.dp)
    }
}

// Google's own button artwork, as on iOS.
@Composable
private fun GoogleButton(model: PlayModel) {
    val context = LocalContext.current
    val cloud = model.cloud
    Image(
        painterResource(R.drawable.google_sign_in), "Sign in with Google",
        Modifier.width(188.dp).defaultMinSize(minHeight = 48.dp)
            .clickable(!cloud.busy, role = Role.Button) {
                cloud.signIn(model.session, model.browser.newLogin()) { model.browser.authorize(context, it) }
            }.alpha(if (cloud.busy) 0.45f else 1f),
    )
}

// Whether a town backs up to this account, and the button that starts or
// stops it. Nothing while signed out.
@Composable
fun BackupControl(model: PlayModel, slot: Slot, modifier: Modifier = Modifier) {
    val owner = model.cloud.user?.id ?: return
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        val link = slot.backup
        if (link != null && link.owner != owner) {
            GlyphImage(Glyph.CLOUD_LOCK, size = 18.dp)
            Body("Linked to another account", Modifier.padding(start = 6.dp))
        } else {
            val (glyph, words) = when {
                slot.pending(owner) -> Glyph.CLOUD_UPLOAD to "Upload pending"
                link != null -> Glyph.CLOUD_SAVED to "Local + cloud"
                else -> Glyph.CLOUD_DEVICE to "Local only"
            }
            GlyphImage(glyph, size = 18.dp)
            Body(words, Modifier.padding(start = 6.dp).weight(1f))
            val title = if (link != null) "Stop backup" else "Upload"
            BasicText(
                title,
                Modifier.defaultMinSize(minHeight = 44.dp).background(ink.copy(alpha = 0.06f), CircleShape)
                    .clickable(role = Role.Button) { model.session.setBackup(slot.id, enabled = link == null) }
                    .semantics { contentDescription = "$title ${slot.title}" }
                    .padding(horizontal = 12.dp, vertical = 12.dp),
                style = heading)
        }
    }
}

// The cloud page of Towns: every backup of this account, the latest of
// each town first, with its earlier versions folded under it. Each
// download opens a new town on this device. Ported from the iOS
// CloudLibrary.
@Composable
fun CloudLibrary(model: PlayModel, user: Login.User) {
    val cloud = model.cloud
    // Leaving the page while downloading must not replace a later game.
    DisposableEffect(cloud) { onDispose { cloud.cancelRestore() } }
    val games = remember(cloud.history) { CloudGame.group(cloud.history) }
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(Glyph.CLOUD, size = 18.dp)
            BasicText(user.email ?: "Signed in", Modifier.padding(start = 6.dp).weight(1f), style = heading)
            if (cloud.busy && cloud.downloading == null) {
                CloudSpinner(Modifier.semantics { contentDescription = "Syncing cloud saves" })
            }
        }
        cloud.notice?.let { Body(it) }
        if (games.isNotEmpty()) {
            Body("Each download opens a new local copy. Your other towns stay as they are.", faint = true)
            for (game in games) CloudGameCard(model, game)
        } else if (!cloud.busy && cloud.notice == null) {
            Column(
                Modifier.fillMaxWidth().padding(vertical = 32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                GlyphImage(Glyph.CLOUD, size = 40.dp, colour = ink.copy(alpha = 0.6f))
                Headline("No cloud saves yet")
                Body("Choose Upload under On device, or upload a town on the web with this Google account.", faint = true)
            }
        }
    }
}

@Composable
private fun CloudGameCard(model: PlayModel, game: CloudGame) {
    var open by rememberSaveable(game.latest.details.id) { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth().catalogueCard(false).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        CloudVersion(model, game.latest)
        if (game.earlier.isNotEmpty()) {
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                    .clickable(role = Role.Button) { open = !open }
                    .semantics { stateDescription = if (open) "Expanded" else "Collapsed" },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText("Earlier versions (${game.earlier.size})", Modifier.weight(1f), style = heading)
                GlyphImage(Glyph.CHEVRON, Modifier.rotate(if (open) 90f else 0f), size = 14.dp)
            }
            if (open) {
                for (town in game.earlier) {
                    Divider()
                    CloudVersion(model, town, earlier = true)
                }
            }
        }
    }
}

@Composable
private fun CloudVersion(model: PlayModel, town: CloudTown, earlier: Boolean = false) {
    val cloud = model.cloud
    val title = town.details.title.ifEmpty { "My town" }
    val downloading = cloud.downloading == town.path
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Title(title, size = if (earlier) 17 else 20)
        Row(verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(Glyph.CLOUD_PEOPLE, Modifier.semantics { contentDescription = "${town.details.people} people" }, size = 16.dp, colour = ink.copy(alpha = 0.75f))
            Body("${town.details.people}", Modifier.padding(start = 4.dp).weight(1f).clearAndSetSemantics {}, faint = true)
            Body(savedAt(town.savedAt), faint = true)
        }
        CapsuleAction(
            if (downloading) "Downloading…" else "Download & Play",
            Modifier.fillMaxWidth(),
            if (downloading) null else Glyph.CLOUD_DOWNLOAD, primary = !earlier, enabled = !cloud.busy,
            name = if (downloading) "Downloading $title" else "Download and play $title",
        ) {
            cloud.restore(town, model.session) {
                model.sheets.close()
                model.menu = false
            }
        }
    }
}


// When a backup was saved, in this phone's time zone. The server's own
// words when they are not a date.
private fun savedAt(text: String): String = try {
    dates.format(OffsetDateTime.parse(text).atZoneSameInstant(ZoneId.systemDefault()))
} catch (_: Exception) {
    text
}

// A small turning ring while the cloud works.
@Composable
private fun CloudSpinner(modifier: Modifier = Modifier) {
    val turn by rememberInfiniteTransition(label = "Cloud spinner").animateFloat(
        0f, 360f, infiniteRepeatable(tween(900, easing = LinearEasing)), label = "Turn")
    Canvas(modifier.size(20.dp).rotate(turn)) {
        drawArc(ink.copy(alpha = 0.7f), 0f, 270f, false, style = Stroke(2.dp.toPx()))
    }
}
