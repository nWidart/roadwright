package com.playroadwright.towns

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.shared.FoldDialog
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun

// The controls the town screens share, after the iOS ones.

val danger = Color(0xFFB82924)

// What the player types, and the words beside a switch.
private val fieldText = heading.copy(fontWeight = FontWeight.Normal, fontSize = 16.sp)

// A wide button in a capsule: yellow for the main action, grey for the
// others, as the iOS `capsuleAction`. A screen reader reads `name` in
// place of the title when there is one.
@Composable
fun CapsuleAction(
    title: String,
    modifier: Modifier = Modifier,
    glyph: Glyph? = null,
    primary: Boolean = true,
    enabled: Boolean = true,
    name: String? = null,
    action: () -> Unit,
) {
    Row(
        modifier.defaultMinSize(minHeight = 48.dp)
            .background(if (primary) sun else ink.copy(alpha = 0.07f), CircleShape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .then(if (name == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = name })
            .alpha(if (enabled) 1f else 0.45f).padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        glyph?.let { GlyphImage(it, size = 18.dp) }
        BasicText(title, style = heading.copy(fontSize = 16.sp), maxLines = 1)
    }
}

// Two or more capsules side by side, or one above the other when the
// text is too large for one row, as iOS chooses with `ViewThatFits`.
@Composable
fun CapsuleRow(content: @Composable (Modifier) -> Unit) {
    if (LocalDensity.current.fontScale > 1.3f) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { content(Modifier.fillMaxWidth()) }
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { content(Modifier.weight(1f)) }
    }
}

// A glyph that does one thing, at least 48 points square for a finger.
@Composable
fun GlyphButton(glyph: Glyph, label: String, modifier: Modifier = Modifier, colour: Color = ink, action: () -> Unit) {
    Box(
        modifier.size(48.dp).clickable(role = Role.Button, onClick = action).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, colour = colour)
    }
}

// The edge of a text field on a card, which is as white as the field.
internal fun Modifier.fieldEdge() = border(1.dp, ink.copy(alpha = 0.3f), RoundedCornerShape(12.dp))

// One line of text to type, with a hint in grey while it is empty.
@Composable
fun TextInput(
    value: String,
    change: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    hint: String = label,
    keyboard: KeyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, autoCorrectEnabled = false),
) {
    BasicTextField(
        value, change,
        modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).semantics { contentDescription = label },
        textStyle = fieldText,
        keyboardOptions = keyboard,
        singleLine = true,
        cursorBrush = SolidColor(ink),
        decorationBox = { field ->
            Box(
                Modifier.background(Color.White, RoundedCornerShape(12.dp)).padding(horizontal = 14.dp, vertical = 13.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (value.isEmpty()) {
                    BasicText(hint, style = fieldText.copy(color = ink.copy(alpha = 0.65f)))
                }
                field()
            }
        },
    )
}

// A switch with its words, as an iOS `Toggle` in a form.
@Composable
fun Toggle(title: String, on: Boolean, change: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).toggleable(on, role = Role.Switch, onValueChange = change),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(title, Modifier.weight(1f), style = fieldText)
        Box(
            Modifier.size(51.dp, 31.dp).background(if (on) ink else ink.copy(alpha = 0.16f), CircleShape).padding(2.dp),
        ) {
            Box(Modifier.offset(x = if (on) 20.dp else 0.dp).size(27.dp).background(Color.White, CircleShape))
        }
    }
}

// A dialog in the game's colours: a title, words, what is typed, and the
// buttons in a row at the bottom, Cancel first.
@Composable
fun TownDialog(
    title: String,
    dismiss: () -> Unit,
    message: String? = null,
    content: @Composable () -> Unit = {},
    buttons: @Composable RowScope.() -> Unit,
) {
    FoldDialog(dismiss) {
        Column(
            Modifier.widthIn(max = 420.dp).background(paper, RoundedCornerShape(20.dp)).verticalScroll(rememberScrollState())
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            BasicText(title, style = heading.copy(fontSize = 17.sp))
            message?.let { BasicText(it, style = heading.copy(fontWeight = FontWeight.Normal)) }
            content()
            Row(
                Modifier.align(Alignment.End),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
                content = buttons,
            )
        }
    }
}

// A button at the foot of a dialog. The one that goes ahead is yellow,
// or red when it cannot be undone.
@Composable
fun DialogButton(title: String, primary: Boolean = false, destructive: Boolean = false, enabled: Boolean = true, action: () -> Unit) {
    BasicText(
        title,
        Modifier.background(
            when {
                destructive -> danger
                primary -> sun
                else -> Color.Transparent
            },
            CircleShape,
        ).clickable(enabled, role = Role.Button, onClick = action).alpha(if (enabled) 1f else 0.45f)
            .padding(horizontal = 18.dp, vertical = 12.dp),
        style = heading.copy(color = if (destructive) Color.White else ink),
        maxLines = 1,
    )
}

// Ask for a name, as the iOS alerts with a text field do. `valid` keeps
// Save off until the name may be used.
@Composable
fun NameDialog(
    title: String,
    message: String,
    initial: String,
    confirm: String,
    valid: (String) -> Boolean,
    dismiss: () -> Unit,
    save: (String) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf(initial) }
    TownDialog(title, dismiss, message, content = { TextInput(name, { name = it }, "Town name") }) {
        DialogButton("Cancel", action = dismiss)
        DialogButton(confirm, primary = true, enabled = valid(name.trim())) {
            dismiss()
            save(name.trim())
        }
    }
}
