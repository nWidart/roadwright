package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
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
import com.playroadwright.game.towns.hour
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.paper
import com.playroadwright.progression.ReportButton
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.fieldEdge
import com.playroadwright.towns.danger
import uniffi.roadwright_native.CoverageChange

// The review of a draft: its name and colour, its route, its service and
// its timetable.
@Composable
internal fun BusService(tool: BusTool, session: Session, transit: Transit, draft: BusDraft) {
    val plan = transit.plan
    val notes = transit.notes
    val hour = session.status?.hour ?: 0
    BusSection("Name and colour") {
        TextInput(draft.name.orEmpty(), { tool.schedule(draft.copy(name = it.take(BUS_NAME))) }, "Line name", Modifier.fieldEdge())
        BusColours(draft.colour) { tool.schedule(draft.copy(colour = it)) }
    }
    BusSection("Stops · ${draft.stops.size}") {
        plan?.problem?.let { BusError(it) }
        if (notes != null && notes.reach.isNotEmpty()) {
            BasicText(
                listOf(notes.reach, notes.transfer).filter { it.isNotEmpty() }.joinToString(" · "),
                style = heading)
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
        ) { count -> tool.schedule(draft.divided(count)) }
        var byGap by rememberSaveable { mutableStateOf(false) }
        BusPicker("Set by", listOf(false, true), byGap, { if (it) "Gap" else "Buses" }) { byGap = it }
        // Before the first start of a day, the last period still runs.
        val running = transit.schedule?.hours?.get(hour)?.period?.toInt()?.takeIf { draft.periods.isNotEmpty() }
        for (i in draft.hours.indices) Period(tool, draft, i, transit, byGap, now = i == running)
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
    if (plan != null && plan.problem == null && schedule != null && draft.stops.size >= 2) {
        BusTimetable(
            tool, draft, plan, schedule, hour, draft.stops.mapIndexed { i, p -> transit.stop(p)?.name ?: "Stop ${i + 1}" })
    }
}

// One period: its name, when it starts, its buses and the gap between them.
// The stepper changes the buses or the gap, and the other one follows. The
// period that runs `now` has the yellow of its hours in the chart below.
@Composable
private fun Period(tool: BusTool, draft: BusDraft, i: Int, transit: Transit, byGap: Boolean, now: Boolean) {
    val count = draft.hours[i][1]
    // Rust still words the draft before the last press for a moment.
    val steps = transit.schedule?.periods?.takeIf { it.size == draft.hours.size }?.get(i)
    val name = steps?.label ?: "Period ${i + 1}"
    val note = transit.notes?.periods?.getOrNull(i)
    val every = if (count == 0) "Off" else note?.every ?: "—"
    @Composable
    fun Words(modifier: Modifier = Modifier) = Column(
        modifier.semantics(mergeDescendants = true) { if (now) stateDescription = "Runs now" },
    ) {
        BasicText(name, style = heading)
        BasicText(if (byGap) busCount(count) else if (count == 0) every else "Every $every", style = caption)
        if (note?.atLimit == true) BasicText("At limit", style = caption.copy(color = danger, fontWeight = FontWeight.Bold))
    }
    @Composable
    fun Hour() {
        val hour = draft.periods.getOrNull(i)?.get(0) ?: return
        val room = draft.startRange(i)
        BusSteps("Start of ${name.lowercase()}", "%02d:00".format(hour), hour > room.first, hour < room.last) { step ->
            tool.schedule(draft.starting(i, hour + step))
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
    if (largeFont() || draft.periods.isNotEmpty()) {
        Column(
            if (now) Modifier.background(sun.copy(alpha = 0.3f), RoundedCornerShape(10.dp)).padding(8.dp) else Modifier,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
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

internal fun busCount(buses: Int) = if (buses == 1) "1 bus" else "$buses buses"

// Minus and plus, with the value between them, as the iOS Stepper. Each
// button reads the value too, so a screen reader says the new one after
// each press.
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
                    val price = listOf(notes.fleetInSchedule, notes.payment).filter { it.isNotEmpty() }.joinToString(" · ")
                    if (price.isNotEmpty()) {
                        BasicText(price, style = caption.copy(color = if (notes.short) danger else ink))
                    }
                }
                ReportButton(if (draft.id == 0u) "Start line" else "Save changes", enabled = notes.canSave) {
                    session.buses(Request.Save)
                }
            }
        }
    }
}
