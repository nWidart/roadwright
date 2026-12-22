package com.playroadwright.help

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.PlayModel
import com.playroadwright.game.towns.numberedTown
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.progression.levelHints
import com.playroadwright.progression.reportCard
import com.playroadwright.shared.Glyph
import com.playroadwright.towns.Body
import com.playroadwright.towns.CapsuleAction
import com.playroadwright.towns.Headline
import com.playroadwright.towns.SheetTitle
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.arc
import uniffi.roadwright_native.HelpTopic
import uniffi.roadwright_native.helpTopics

private val question = Glyph(
    arc(12f, 12f, 9f), arc(12f, 9.5f, 2.6f, 180f, 400f), floatArrayOf(14f, 11.2f, 12f, 13f, 12f, 14.2f),
    floatArrayOf(12f, 16.6f, 12f, 17f))

val Glyph.Companion.HELP: Glyph get() = question

// The reference of the web game, told for a finger. Rust has the words.
fun showHelp(model: PlayModel) = model.sheets.show("Help", tall = true) { HelpSheet(model) }

@Composable
private fun HelpSheet(model: PlayModel) {
    val session = model.session
    val hints = levelHints()
    var search by rememberSaveable { mutableStateOf("") }
    // Null until Rust says by which rules the town plays.
    val numbered by produceState<Boolean?>(null, session.map == null) { value = session.numberedTown() ?: true }
    val topics = remember(numbered, search) { numbered?.let { helpTopics(it, false, search) } }
    Column(Modifier.fillMaxWidth()) {
        SheetTitle("Help", done = model.sheets::close)
        TextInput(
            search, { search = it }, "Search help",
            Modifier.padding(horizontal = 18.dp).border(1.dp, ink.copy(alpha = 0.3f), RoundedCornerShape(12.dp)),
            keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search))
        val scroll = rememberScrollState()
        LaunchedEffect(search) { scroll.scrollTo(0) }
        Column(
            // As tall for one result as for all, so the field stays put.
            Modifier.weight(1f).verticalScroll(scroll).padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (search.isBlank()) {
                CapsuleAction("Show hints again", Modifier.fillMaxWidth(), primary = false) {
                    hints.show(true)
                    model.sheets.close()
                    model.menu = false
                }
            } else if (topics != null) {
                Count(topics.sumOf { it.entries.size })
            }
            for (topic in topics.orEmpty()) Topic(topic)
        }
    }
}

// A screen reader hears how many entries a search leaves.
@Composable
private fun Count(results: Int) {
    val words = if (results == 0) "No results" else if (results == 1) "1 result" else "$results results"
    Body(words, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    if (results == 0) Body("Try a tool name or a word like “bridge”. Clear the search to see everything.", faint = true)
}

@Composable
private fun Topic(topic: HelpTopic) {
    Headline(topic.title, Modifier.padding(top = 6.dp))
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        for (entry in topic.entries) {
            Column(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(3.dp)) {
                BasicText(entry.name, style = heading.copy(fontSize = 15.sp))
                BasicText(entry.detail, style = heading.copy(fontSize = 15.sp, fontWeight = FontWeight.Normal))
            }
        }
    }
}
