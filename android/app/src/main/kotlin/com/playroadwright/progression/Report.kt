package com.playroadwright.progression

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.edit
import com.playroadwright.caption
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun

// The pieces the progress sheets share: the overview, the accounts and the
// land. They follow the look of the iOS sheets.

internal val reportBody = heading.copy(fontWeight = FontWeight.Normal)
internal val reportFootnote = caption.copy(fontSize = 13.sp)
internal val reportHeadline = heading.copy(fontSize = 17.sp)

// The title and the button of a sheet, over a column that scrolls.
@Composable
internal fun ReportSheet(
    title: String,
    button: String,
    action: () -> Unit,
    subtitle: String? = null,
    scroll: ScrollState = rememberScrollState(),
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                BasicText(title, Modifier.semantics { heading() }, style = heading.copy(fontSize = 22.sp))
                subtitle?.let { BasicText(it, style = caption) }
            }
            ReportButton(button, action = action)
        }
        Spacer(Modifier.height(10.dp))
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(scroll).padding(2.dp)
                .padding(bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            content = content,
        )
    }
}

// A yellow capsule with bold words, such as Done.
@Composable
internal fun ReportButton(text: String, fill: Color = sun, enabled: Boolean = true, action: () -> Unit) {
    BasicText(
        text,
        Modifier.defaultMinSize(minHeight = 48.dp).background(fill, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = action).alpha(if (enabled) 1f else 0.45f)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        style = heading.copy(fontSize = 14.sp, color = ink))
}

// A white card with a thin edge, as the catalogue cards.
internal fun Modifier.reportCard(padding: Dp = 14.dp): Modifier {
    val shape = RoundedCornerShape(15.dp)
    return fillMaxWidth().background(Color.White, shape).border(1.dp, ink.copy(alpha = 0.2f), shape).padding(padding)
}

// A card tinted with the sun, for what matters most on a sheet.
internal fun Modifier.sunCard(): Modifier =
    fillMaxWidth().background(sun.copy(alpha = 0.28f), RoundedCornerShape(16.dp)).padding(14.dp)

@Composable
internal fun ReportHeader(text: String, modifier: Modifier = Modifier) {
    BasicText(text, modifier.semantics { heading() }, style = reportHeadline)
}

// A title on the left and its value on the right, or below it when the
// two do not fit on one line.
@Composable
internal fun ReportRow(
    title: String,
    value: String,
    modifier: Modifier = Modifier,
    style: TextStyle = reportBody,
    valueStyle: TextStyle = style,
) {
    // As the iOS LabeledContent does at a large font.
    FlowRow(
        modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(title, Modifier.padding(end = 8.dp), style = style)
        BasicText(value, style = valueStyle)
    }
}

// A switch with its words, as the iOS Toggle.
@Composable
internal fun ReportToggle(title: String, on: Boolean, change: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .toggleable(on, role = Role.Switch, onValueChange = change),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(title, Modifier.weight(1f).padding(end = 8.dp), style = reportBody)
        Box(
            Modifier.size(51.dp, 31.dp).background(if (on) ink else ink.copy(alpha = 0.16f), CircleShape).padding(2.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(Modifier.offset(x = if (on) 20.dp else 0.dp).size(27.dp).background(Color.White, CircleShape))
        }
    }
}

// A row that opens to show more, as the iOS DisclosureGroup.
@Composable
internal fun ReportDisclosure(label: @Composable Modifier.() -> Unit, content: @Composable ColumnScope.() -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    ReportDisclosure(label, open, { open = it }, content = content)
}

// The same for a caller that keeps whether it is open. `title` goes on the
// row that opens it.
@Composable
internal fun ReportDisclosure(
    label: @Composable Modifier.() -> Unit,
    open: Boolean,
    change: (Boolean) -> Unit,
    title: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            title.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
                .toggleable(open, role = Role.DropdownList, onValueChange = change),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Modifier.weight(1f).label()
            GlyphImage(Glyph.MORE, Modifier.rotate(if (open) 180f else 90f), size = 14.dp)
        }
        if (open) content()
    }
}

// Whether the level button shows a hint beside the star. iOS keeps the
// switch in its own settings, and so does this, in the app's default
// preferences.
internal class LevelHints private constructor(private val preferences: SharedPreferences) {
    var shown by mutableStateOf(preferences.getBoolean(KEY, true))
        private set

    // A write from elsewhere, such as a settings screen, reaches the button
    // too. Preferences hold their listeners weakly, so keep this one here.
    private val listener = SharedPreferences.OnSharedPreferenceChangeListener { changed, key ->
        // No key: the preferences were cleared.
        if (key == null || key == KEY) shown = changed.getBoolean(KEY, true)
    }

    init {
        preferences.registerOnSharedPreferenceChangeListener(listener)
    }

    fun show(on: Boolean) {
        shown = on
        preferences.edit { putBoolean(KEY, on) }
    }

    companion object {
        private const val KEY = "showLevelHints"
        private var last: LevelHints? = null

        // One for the whole app, so the switch and the button agree.
        fun of(context: Context): LevelHints {
            val preferences = context.getSharedPreferences("${context.packageName}_preferences", Context.MODE_PRIVATE)
            return last?.takeIf { it.preferences === preferences } ?: LevelHints(preferences).also { last = it }
        }
    }
}

@Composable
internal fun levelHints(): LevelHints {
    val context = LocalContext.current
    return remember(context) { LevelHints.of(context) }
}
