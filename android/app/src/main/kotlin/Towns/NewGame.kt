package com.playroadwright

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.ClassicMap
import com.playroadwright.game.Slot
import com.playroadwright.game.Source
import com.playroadwright.game.StartMap
import com.playroadwright.game.Town
import kotlin.random.Random

// A new campaign town: a name, then a made-up map from a seed, the
// original Hamlet or one of the three web scenarios. Ported from the iOS
// NewGame.
@Composable
fun ColumnScope.NewGame(slots: List<Slot>, start: (Source) -> Unit) {
    var name by rememberSaveable { mutableStateOf("") }
    var classic by rememberSaveable { mutableStateOf<ClassicMap?>(null) }
    var randomSeed by rememberSaveable { mutableLongStateOf(newSeed()) }
    var seedText by rememberSaveable { mutableStateOf("") }
    val map: StartMap? = classic?.let(StartMap::Classic)
        ?: if (seedText.isEmpty()) StartMap.Seed(randomSeed.toUInt()) else StartMap.fromSeedText(seedText)
    val longName = name.trim().length > Town.NAME_LIMIT

    @Composable
    fun Option(value: ClassicMap, glyph: Glyph, detail: String) {
        Choice(value.title, glyph, detail, classic == value, Modifier.catalogueCard(classic == value)) { classic = value }
    }

    Column(
        Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Title("Campaign")
        Body("Earn money and unlock tools through missions. This town autosaves separately.")
        Headline("Town name")
        TextInput(name, { name = it }, "Town name", Modifier.catalogueCard(false), hint = map?.suggestedName(slots) ?: "Town name")
        if (longName) {
            Body("Use a shorter town name. Some symbols count twice towards the 48 character limit.", colour = danger)
        }
        Headline("Map", Modifier.padding(top = 8.dp))
        Column(Modifier.fillMaxWidth().catalogueCard(classic == null)) {
            Choice(
                if (seedText.isEmpty()) "Random map" else "Seeded map", Glyph.DICE,
                "Roll the dice or enter a map seed.", classic == null,
            ) { classic = null }
            if (classic == null) {
                Row(
                    Modifier.padding(start = 12.dp, end = 12.dp, bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextInput(
                        seedText, { seedText = it }, "Map seed", Modifier.weight(1f), hint = randomSeed.toString(),
                        keyboard = KeyboardOptions(keyboardType = KeyboardType.Number, autoCorrectEnabled = false))
                    Box(
                        Modifier.size(44.dp).background(sun, CircleShape)
                            .clickable(role = Role.Button) {
                                seedText = ""
                                randomSeed = newSeed()
                            }.semantics { contentDescription = "Roll a random seed" },
                        contentAlignment = Alignment.Center,
                    ) { GlyphImage(Glyph.ROLL) }
                }
                if (map == null) {
                    Body("Enter a whole number from 0 to 4294967295.", Modifier.padding(start = 12.dp, end = 12.dp, bottom = 12.dp), colour = danger)
                }
            }
        }
        Option(ClassicMap.HAMLET, Glyph.HOUSE, "Start small on the original map.")
        Headline("Scenarios", Modifier.padding(top = 8.dp))
        Option(ClassicMap.RIVER, Glyph.WAVES, "Get six residents to work on the opposite bank.")
        Option(ClassicMap.FREIGHT, Glyph.TRUCK, "Deliver six farm loads to shops at least 250 m west.")
        Option(ClassicMap.PEAK, Glyph.SUNRISE, "Get eight office workers in on time in one day.")
    }
    CapsuleAction(
        "Start game", Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 8.dp),
        enabled = map != null && !longName,
    ) { map?.let { start(Source.New(it, name)) } }
}

// A seed from 0 to 4294967295.
private fun newSeed() = Random.nextLong(0, 1L shl 32)

// One map to start from: a glyph, its name and what it asks of the player.
@Composable
private fun Choice(title: String, glyph: Glyph, detail: String, selected: Boolean, modifier: Modifier = Modifier, choose: () -> Unit) {
    Row(
        modifier.fillMaxWidth().clickable(role = Role.RadioButton, onClick = choose).padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, Modifier.width(32.dp), size = 26.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            BasicText(title, style = heading.copy(fontSize = 17.sp))
            Body(detail, colour = ink.copy(alpha = 0.78f))
        }
        GlyphImage(if (selected) Glyph.SAVED else Glyph.RING, Modifier.alpha(if (selected) 1f else 0.35f), size = 22.dp)
    }
}
