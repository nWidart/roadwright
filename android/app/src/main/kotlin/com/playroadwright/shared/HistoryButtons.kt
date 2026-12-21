package com.playroadwright.shared

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.caption
import com.playroadwright.game.Session

// Undo and Redo. Each is dimmed when there is nothing to take back or
// bring back, or while the tool is busy. Redo always shows, so an edit
// never moves the bar, as on iOS.
@Composable
fun HistoryButtons(session: Session) {
    HistoryButton(Glyph.UNDO, "Undo", session.canUndo, session::undo)
    HistoryButton(Glyph.REDO, "Redo", session.canRedo, session::redo)
}

@Composable
private fun HistoryButton(glyph: Glyph, name: String, enabled: Boolean, action: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .semantics { contentDescription = name }.alpha(if (enabled) 1f else 0.32f),
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, size = 18.dp)
    }
}

// The same with a word under each glyph, as the iOS tool bars show them.
@Composable
fun LabelledHistoryButtons(session: Session) {
    LabelledHistoryButton(Glyph.UNDO, "Undo", session.canUndo, session::undo)
    LabelledHistoryButton(Glyph.REDO, "Redo", session.canRedo, session::redo)
}

// A fixed 44 by 48 frame whose word shrinks, as the iOS ToolCaption, so
// the bar never moves as the text grows.
@Composable
private fun LabelledHistoryButton(glyph: Glyph, name: String, enabled: Boolean, action: () -> Unit) {
    Column(
        Modifier.size(44.dp, 48.dp).clickable(enabled, role = Role.Button, onClick = action)
            .clearAndSetSemantics { contentDescription = name }.alpha(if (enabled) 1f else 0.32f),
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(glyph, Modifier.height(23.dp))
        BasicText(name, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1, autoSize = CAPTION_SIZE)
    }
}

private val CAPTION_SIZE = TextAutoSize.StepBased(minFontSize = 9.sp, maxFontSize = 12.sp)
