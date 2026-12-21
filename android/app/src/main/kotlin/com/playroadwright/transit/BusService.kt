package com.playroadwright.transit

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
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.transit.BusBudget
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
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import com.playroadwright.towns.danger

// The review of a draft: its route, its service and its timetable.
// Ported from the iOS BusService.
@Composable
internal fun BusService(tool: BusTool, transit: Transit, draft: BusDraft) {
    val plan = transit.plan
    BusSection("Route") {
        if (plan != null) {
            val issue = plan.problem
            if (issue != null) {
                BasicText(issue, style = reportBody.copy(color = danger))
            } else if (draft.stops.size >= 2) {
                ReportRow("Round trip", busDuration(plan.seconds))
                ReportRow("Workers in reach", "${plan.demand} direct · ${plan.connections} via transfer")
                ReportRow("Network coverage", "+${plan.gained} / −${plan.lost}")
            }
        }
        if (draft.stops.size < 2) BasicText("Choose at least two stops. Buses return along the same route.", style = reportBody)
        for ((i, point) in draft.stops.withIndex()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.size(26.dp).background(sun, CircleShape), contentAlignment = Alignment.Center) {
                    BasicText("${i + 1}", style = caption.copy(fontWeight = FontWeight.Bold))
                }
                BasicText(transit.stop(point)?.name ?: "New stop", Modifier.weight(1f), style = reportBody)
                StopMenu(i, tool)
            }
        }
        BusAction("Continue on map", action = tool::closePage)
    }
    BusSection("Service") {
        BusPicker(
            "Schedule", listOf(0, 3, 4, 5), draft.periods.size,
            { if (it == 0) "All day" else "$it periods" },
        ) { count -> tool.schedule(periodsFor(draft, count)) }
        if (draft.periods.isEmpty()) {
            BusStepper("Buses · ${draft.fleet}", draft.fleet, 1..6) { tool.schedule(draft.copy(fleet = it)) }
            if (plan != null && plan.seconds > 0) ReportRow("Estimated gap", gap(draft, plan.seconds, draft.fleet))
        } else {
            for (i in draft.periods.indices) Period(tool, draft, i, plan?.seconds)
            BasicText("Each period runs until the next starts. Set zero buses for time off.", style = reportFootnote)
        }
        BusPicker("Minimum departure gap", listOf(5u, 10u, 20u, 40u), draft.interval, { busDuration(it.toDouble()) }) {
            tool.schedule(draft.copy(interval = it))
        }
    }
    if (plan != null && plan.problem == null && draft.stops.size >= 2) {
        BusTimetable(
            tool, draft, plan, if (draft.id == 0u) emptyList() else transit.history,
            draft.stops.mapIndexed { i, p -> transit.stop(p)?.name ?: "Stop ${i + 1}" })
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

private fun gap(draft: BusDraft, seconds: Double, count: Int): String =
    if (count == 0) "Off" else busDuration(maxOf(draft.interval.toDouble(), seconds / count))

// One period: when it starts and how many buses it runs.
@Composable
private fun Period(tool: BusTool, draft: BusDraft, i: Int, seconds: Double?) {
    val periods = draft.periods
    val start = if (i == 0) 0 else periods[i - 1][0] + 1
    val end = if (i + 1 == periods.size) 23 else periods[i + 1][0] - 1
    val hour = periods[i][0]
    val count = periods[i][1]
    fun change(slot: Int, value: Int) = tool.schedule(
        draft.copy(periods = periods.mapIndexed { k, row -> if (k == i) row.toMutableList().also { it[slot] = value } else row }))
    @Composable
    fun Buses(modifier: Modifier = Modifier) = Column(modifier) {
        BasicText("$count bus${if (count == 1) "" else "es"}", style = reportBody)
        if (seconds != null && seconds > 0) BasicText(gap(draft, seconds, count), style = caption)
    }
    @Composable
    fun Hour() = BusSteps("Start hour", "%02d:00".format(hour), hour > start, hour < end) { change(0, hour + it) }
    @Composable
    fun Count() = BusSteps("Buses", "$count", count > 0, count < 6) { change(1, count + it) }
    // Past the font size the bars stop at, the buses go above the two
    // steppers, which leave them too little room beside.
    if (largeFont()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Buses()
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Hour()
                Count()
            }
        }
    } else {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Hour()
            Buses(Modifier.weight(1f))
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
internal fun BusPurchase(session: Session, transit: Transit, draft: BusDraft, budget: BusBudget) {
    val line = transit.line(draft.id)
    val price = draft.purchase(budget, line)
    val plan = transit.plan
    val valid = draft.peak > 0 && draft.stops.size >= 2 && plan != null && plan.problem == null &&
        price <= maxOf(0, budget.cash)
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
                    when {
                        line?.paused == true -> BasicText("Assign on resume", style = caption)
                        budget.free -> BasicText("Free service", style = caption)
                        else -> {
                            BasicText(
                                "${dollars(price, signed = false)} now · ${dollars(draft.daily(budget.daily), signed = false)}/day",
                                style = caption.copy(fontWeight = FontWeight.Bold))
                            BasicText(
                                "${dollars(budget.cash - price, signed = false)} left",
                                style = caption.copy(color = if (price > budget.cash) danger else ink))
                        }
                    }
                    BasicText("${draft.peak} required · ${budget.available} spare", style = caption)
                }
                BasicText(
                    if (draft.id == 0u) "Start line" else "Save changes",
                    Modifier.defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
                        .clickable(valid, role = Role.Button) { session.buses(Request.Change(draft.service)) }
                        .alpha(if (valid) 1f else 0.45f).padding(horizontal = 16.dp, vertical = 12.dp),
                    style = heading.copy(fontSize = 14.sp))
            }
        }
    }
}
