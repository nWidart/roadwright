package com.playroadwright.roads.clipboard

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.LocalCovers
import com.playroadwright.caption
import com.playroadwright.covering
import com.playroadwright.game.Session
import com.playroadwright.game.roads.clipboard.ClipboardTool
import com.playroadwright.game.roads.clipboard.openClipboard
import com.playroadwright.game.roads.clipboard.summary
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.roads.advanced.RoadToolCard
import com.playroadwright.roads.removalRed
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TownDialog
import uniffi.roadwright_native.ClipboardPreview

// The Copy area card of the road catalogue's Tools tab, as iOS has it
// in RoadTools. The card is chosen while the clipboard is open.
val copyAreaToolCard = RoadToolCard(
    "Copy area", Glyph.CLIPBOARD_COPY_AREA, "Copy, cut and paste",
    active = { it.tool is ClipboardTool },
) { it.openClipboard() }

// The line above the bar and, while it selects, the filters and Paste
// previous copy. Ported from the iOS ClipboardHint.
@Composable
fun ClipboardHint(tool: ClipboardTool) {
    Column(
        Modifier.widthIn(max = 346.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val hint = tool.hint
        BasicText(
            hint.text,
            Modifier.background(paper, RoundedCornerShape(16.dp)).padding(horizontal = 12.dp, vertical = 6.dp),
            style = caption.copy(
                color = if (hint.refused) Color(0xFF991F1A) else ink, fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center))
        if (tool.pasting) return@Column
        val enabled = !tool.busy && !tool.moving
        // A bar: its text stops growing where the bar runs out of room.
        BarText {
            Row(
                Modifier.fillMaxWidth().covering(LocalCovers.current).background(paper, CircleShape).padding(3.dp)
                    .alpha(if (enabled) 1f else 0.4f),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ClipboardFilter("Roads", tool.preview?.segments, tool.roads, enabled) { tool.filter(!tool.roads, tool.buildings) }
                ClipboardFilter("Buildings", tool.preview?.buildings, tool.buildings, enabled) {
                    tool.filter(tool.roads, !tool.buildings)
                }
                if (tool.hasCopy) {
                    Box(
                        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = tool::resumePaste)
                            .semantics { contentDescription = "Paste previous copy" },
                        contentAlignment = Alignment.Center,
                    ) {
                        GlyphImage(Glyph.CLIPBOARD_PASTE)
                    }
                }
            }
        }
    }
}

// One filter: its name and how many of them the box holds, on yellow
// while the box takes them.
@Composable
private fun RowScope.ClipboardFilter(name: String, count: UInt?, on: Boolean, enabled: Boolean, action: () -> Unit) {
    Row(
        Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
            .background(if (on) sun else Color.Transparent, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .semantics(mergeDescendants = true) { selected = on }
            .padding(horizontal = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(if (on) Glyph.CLIPBOARD_ON else Glyph.CLIPBOARD_OFF, size = 18.dp)
        val style = heading.copy(fontSize = 14.sp)
        BasicText(name, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
        count?.let { BasicText("$it", style = style, maxLines = 1) }
    }
}

// The bar: Cut and Copy while it selects, New box and Paste while it
// pastes. Cut asks first. Ported from the iOS ClipboardActions.
@Composable
fun RowScope.ClipboardActions(tool: ClipboardTool) {
    var cutting by remember { mutableStateOf<ClipboardPreview?>(null) }
    if (tool.pasting) {
        ClipboardAction("New box", enabled = !tool.busy, description = "New selection", perform = tool::newSelection)
        ClipboardAction("Paste", enabled = tool.canPaste, primary = true, perform = tool::pasteArea)
    } else {
        ClipboardAction("Cut", enabled = tool.canTake, colour = removalRed) { cutting = tool.preview }
        ClipboardAction("Copy", enabled = tool.canTake, primary = true) {
            tool.preview?.let { tool.takeArea(cut = false, id = it.id) }
        }
    }
    cutting?.let { draft ->
        val dismiss = { cutting = null }
        val loss = if (draft.plots.isEmpty()) "The selected roads will be removed."
        else "Residents leave and workers lose their jobs. Undo restores empty buildings."
        TownDialog("Cut this selection?", dismiss, draft.summary + "\n" + loss) {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Cut", destructive = true) {
                dismiss()
                tool.takeArea(cut = true, id = draft.id)
            }
        }
    }
}

@Composable
private fun RowScope.ClipboardAction(
    title: String,
    enabled: Boolean,
    primary: Boolean = false,
    colour: Color = ink,
    description: String? = null,
    perform: () -> Unit,
) {
    BasicText(
        title,
        Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
            .background(if (primary && enabled) sun else Color.Transparent, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = perform)
            .then(if (description == null) Modifier else Modifier.semantics { contentDescription = description })
            .alpha(if (enabled) 1f else 0.4f)
            .padding(vertical = 12.dp),
        style = heading.copy(fontSize = 14.sp, color = colour, textAlign = TextAlign.Center),
        maxLines = 1)
}
