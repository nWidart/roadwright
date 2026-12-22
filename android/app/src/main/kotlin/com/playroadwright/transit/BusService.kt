package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.transit.BusDraft
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.busDuration
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.paper
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.danger
import uniffi.roadwright_native.CoverageChange

// The review of a draft: its name and colour, its route, its service and
// its timetable.
@Composable
internal fun BusService(tool: BusTool, session: Session, transit: Transit, draft: BusDraft) {
    val plan = transit.plan
    val notes = transit.notes
    val routed = plan != null && plan.problem == null && draft.stops.size >= 2
    BusSection("Name and colour") {
        TextInput(draft.name.orEmpty(), { tool.schedule(draft.copy(name = it.take(BUS_NAME))) }, "Line name", Modifier.busField())
        BusColours(draft.colour) { tool.schedule(draft.copy(colour = it)) }
    }
    BusSection("Stops · ${draft.stops.size}") {
        plan?.problem?.let { BusError(it) }
        if (notes != null && notes.reach.isNotEmpty()) {
            BasicText(
                listOf(notes.reach, notes.transfer).filter { it.isNotEmpty() }.joinToString(" · "),
                style = reportBody.copy(fontWeight = FontWeight.Bold))
            BasicText(
                notes.coverage,
                style = reportBody.copy(color = if (notes.coverageChange == CoverageChange.LOSS) danger else ink))
        }
        if (draft.stops.size < 2) BasicText("Choose at least two stops. Buses return along the same route.", style = reportBody)
        for ((i, point) in draft.stops.withIndex()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                StopNumber(i + 1)
                Column(Modifier.weight(1f)) {
                    BasicText(transit.stop(point)?.name ?: "New stop", style = reportBody)
                    notes?.stops?.getOrNull(i)?.let { BasicText(it, style = caption) }
                }
                StopMenu(i, tool)
            }
        }
        plan?.let { BasicText("${it.reach.toInt()} m walk to each stop", style = reportFootnote) }
        BusAction("Continue on map", action = tool::closePage)
    }
    BusSection("Service") {
        BusPicker(
            "Periods", listOf(0, 3, 4, 5), draft.periods.size,
            { if (it == 0) "All day" else "$it periods" },
        ) { count -> tool.schedule(periodsFor(draft, count)) }
        var byGap by rememberSaveable { mutableStateOf(false) }
        BusPicker("Set by", listOf(false, true), byGap, { if (it) "Gap" else "Buses" }) { byGap = it }
        for (i in draft.hours.indices) Period(tool, draft, i, transit, byGap)
        notes?.let {
            BasicText(it.schedule, style = reportFootnote)
            if (it.noService.isNotEmpty()) BusError(it.noService)
        }
        BusPicker("Minimum gap at stop 1", listOf(5u, 10u, 20u, 40u), draft.interval, { busDuration(it.toDouble()) }) {
            tool.schedule(draft.copy(interval = it))
        }
        for (text in listOfNotNull(notes?.service, notes?.wait, notes?.advice, notes?.breakEven, notes?.fare)) {
            if (text.isNotEmpty()) BasicText(text, style = reportFootnote)
        }
    }
    val schedule = transit.schedule
    if (plan != null && schedule != null && routed) {
        // The clock reads "Day 3 07:12".
        val hour = session.status?.clock?.substringAfterLast(' ')?.substringBefore(':')?.toIntOrNull() ?: 0
        BusTimetable(
            tool, draft, plan, schedule, hour, draft.stops.mapIndexed { i, p -> transit.stop(p)?.name ?: "Stop ${i + 1}" })
    }
}

// The periods for "All day" or three to five periods. Each new period
// keeps the buses of the period it starts in.
private fun periodsFor(draft: BusDraft, count: Int): BusDraft {
    if (count == draft.periods.size) return draft
    val starts = mapOf(3 to listOf(6, 16, 20), 4 to listOf(6, 10, 16, 20), 5 to listOf(6, 10, 16, 20, 23))
    val old = draft.periods
    val fleet = maxOf(1, draft.peak)
    val periods = starts[count].orEmpty().map { hour ->
        val previous = old.lastOrNull { it[0] <= hour } ?: old.lastOrNull()
        listOf(hour, previous?.get(1) ?: fleet)
    }
    return draft.copy(fleet = fleet, periods = periods)
}

// One period: its name, when it starts, its buses and the gap between them.
// The stepper changes the buses or the gap, and the other one follows.
@Composable
private fun Period(tool: BusTool, draft: BusDraft, i: Int, transit: Transit, byGap: Boolean) {
    val periods = draft.periods
    val count = draft.hours[i][1]
    // Rust still words the draft before the last press for a moment.
    val steps = transit.schedule?.periods?.takeIf { it.size == draft.hours.size }?.get(i)
    val name = steps?.label ?: "Period ${i + 1}"
    val note = transit.notes?.periods?.getOrNull(i)
    val every = if (count == 0) "Off" else note?.every ?: "—"
    val buses = if (count == 1) "1 bus" else "$count buses"
    @Composable
    fun Words(modifier: Modifier = Modifier) = Column(modifier) {
        BasicText(name, style = reportBody.copy(fontWeight = FontWeight.Bold))
        BasicText(if (byGap) buses else if (count == 0) every else "Every $every", style = caption)
        if (note?.atLimit == true) BasicText("At limit", style = caption.copy(color = danger, fontWeight = FontWeight.Bold))
    }
    @Composable
    fun Hour() {
        val hour = periods.getOrNull(i)?.get(0) ?: return
        val start = if (i == 0) 0 else periods[i - 1][0] + 1
        val end = if (i + 1 == periods.size) 23 else periods[i + 1][0] - 1
        BusSteps("Start of ${name.lowercase()}", "%02d:00".format(hour), hour > start, hour < end) { step ->
            tool.schedule(draft.copy(periods = periods.mapIndexed { k, row -> if (k == i) listOf(hour + step, row[1]) else row }))
        }
    }
    @Composable
    fun Count() {
        // A shorter gap takes one more bus.
        val less = if (byGap) steps?.more else steps?.fewer
        val more = if (byGap) steps?.longer else steps?.more
        BusSteps(
            "$name ${if (byGap) "gap" else "buses"}", if (byGap) every else "$count", less != null, more != null,
        ) { step -> (if (step > 0) more else less)?.let { tool.schedule(draft.running(i, it.toInt())) } }
    }
    // The words go above the two steppers, which leave them too little room
    // beside. One service all day has a single stepper.
    if (largeFont() || periods.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Words()
            FlowRow(
                Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Hour()
                Count()
            }
        }
    } else {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Words(Modifier.weight(1f))
            Count()
        }
    }
}

// A value with a minus and a plus, as the iOS Stepper.
@Composable
internal fun BusStepper(title: String, value: Int, range: IntRange, shown: String = "$value", change: (Int) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        BasicText(title, Modifier.weight(1f), style = reportBody)
        BusSteps(title, shown, value > range.first, value < range.last) { change(value + it) }
    }
}

// Minus and plus, with the value between them. Each button reads the
// value too, so a screen reader says the new one after each press.
@Composable
internal fun BusSteps(label: String, value: String, down: Boolean, up: Boolean, step: (Int) -> Unit) {
    Row(
        Modifier.background(ink.copy(alpha = 0.07f), RoundedCornerShape(10.dp)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StepButton("−", "Less: $label", value, down) { step(-1) }
        // The buttons read the value, so TalkBack does not stop on it alone.
        BasicText(
            value, Modifier.widthIn(min = 44.dp).clearAndSetSemantics {},
            style = reportBody.copy(textAlign = TextAlign.Center))
        StepButton("+", "More: $label", value, up) { step(1) }
    }
}

@Composable
private fun StepButton(sign: String, label: String, value: String, enabled: Boolean, action: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .clearAndSetSemantics {
                contentDescription = label
                stateDescription = value
            }.alpha(if (enabled) 1f else 0.3f),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(sign, style = heading.copy(fontSize = 20.sp))
    }
}

// One choice among a few, under its title, in the road options' picker.
@Composable
internal fun <T> BusPicker(title: String, options: List<T>, chosen: T, name: (T) -> String, choose: (T) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BasicText(title, style = reportBody)
        RoadSegments(options.map(name), options.indexOf(chosen), title) { choose(options[it]) }
    }
}

// Insert a stop before or after this one, or take it out of the route.
@Composable
private fun StopMenu(i: Int, tool: BusTool) {
    var open by rememberSaveable { mutableStateOf(false) }
    Box {
        Box(
            Modifier.size(44.dp).clickable(role = Role.Button) { open = true }
                .semantics { contentDescription = "Edit stop ${i + 1}" },
            contentAlignment = Alignment.Center,
        ) {
            GlyphImage(Glyph.TRANSIT_MORE, size = 22.dp)
        }
        if (open) {
            Popup(Alignment.TopEnd, onDismissRequest = { open = false }, properties = PopupProperties(focusable = true)) {
                Column(
                    Modifier.width(220.dp).shadow(8.dp, RoundedCornerShape(14.dp))
                        .background(paper, RoundedCornerShape(14.dp)).padding(horizontal = 14.dp, vertical = 4.dp),
                ) {
                    BusAction("Insert before") {
                        open = false
                        tool.insert(i)
                    }
                    BusAction("Insert after") {
                        open = false
                        tool.insert(i + 1)
                    }
                    BusAction("Remove from route", destructive = true) {
                        open = false
                        tool.removeStop(i)
                    }
                }
            }
        }
    }
}

// What starting or saving the line costs, and the button that does it.
@Composable
internal fun BusPurchase(session: Session, transit: Transit, draft: BusDraft) {
    val line = transit.line(draft.id)
    val notes = transit.notes ?: return
    // The footer is a bar: its text stops growing as the bars do, so the
    // route above keeps room at the largest text sizes.
    BarText {
        Column(Modifier.padding(bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Divider()
            if (line != null && line.stops != draft.stops) {
                BasicText("Changing stops interrupts current journeys.", style = reportFootnote)
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    BasicText(notes.peak, style = caption.copy(fontWeight = FontWeight.Bold))
                    val price = listOf(notes.fleet, notes.payment).filter { it.isNotEmpty() }.joinToString(" · ")
                    if (price.isNotEmpty()) {
                        BasicText(price, style = caption.copy(color = if (notes.short) danger else ink))
                    }
                }
                BasicText(
                    if (draft.id == 0u) "Start line" else "Save changes",
                    Modifier.defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
                        .clickable(notes.canSave, role = Role.Button) { session.buses(Request.Save) }
                        .alpha(if (notes.canSave) 1f else 0.45f).padding(horizontal = 16.dp, vertical = 12.dp),
                    style = heading.copy(fontSize = 14.sp))
            }
        }
    }
}
