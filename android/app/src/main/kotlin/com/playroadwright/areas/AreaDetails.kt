package com.playroadwright.areas

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.playroadwright.game.areas.AreaMarket
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.areas.AreaReport
import com.playroadwright.game.areas.MapArea
import com.playroadwright.heading
import com.playroadwright.progression.ReportButton
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.ReportSheet
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.reportFootnote
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.TownDialog
import com.playroadwright.towns.danger
import uniffi.roadwright_native.AreaNotes

// The sheet of the planner: the name and speciality of the draft, or the
// report of the selected area and the region. Ported from the iOS
// AreaDetails.
@Composable
fun AreaDetails(planner: AreaPlanner, close: () -> Unit) {
    val report = planner.report ?: return
    val draft = planner.draft
    val selection = planner.selection
    // Show a town on the planner's map.
    val showTown = { id: Long ->
        planner.show(id)
        close()
    }
    // Kept through a turn or a fold, for the area it was asked about.
    var removing by rememberSaveable(selection?.id) { mutableStateOf(false) }
    val title = if (draft == null) selection?.name ?: "Towns & districts" else "Name & market"
    ReportSheet(title, "Done", close) {
        val plan = report.plan
        if (draft == null && (selection?.parent ?: 0L) == 0L && plan != null) {
            Section("Plan a second town") {
                BasicText(plan, style = reportBody)
                if (report.focus != null) {
                    ReportButton("Show blue ring") {
                        planner.showRing()
                        close()
                    }
                }
            }
        }
        if (draft != null) {
            val area = draft.area
            Section(null, footer = area.market.supply + " Save on the map to apply your changes.") {
                TextInput(area.name, { draft.area = draft.area.copy(name = it) }, "Name")
                Row(verticalAlignment = Alignment.CenterVertically) {
                    BasicText("Speciality", Modifier.weight(1f), style = reportBody)
                    AreaMenu(
                        AreaMarket.entries.map { market -> market.title to { draft.area = draft.area.copy(market = market) } },
                        enabled = true, "Speciality", area.market.title, style = reportBody,
                    )
                }
            }
            Totals(planner, report, area)
            if (report.areas.any { it.id == area.id }) {
                // A red row of its own, as the iOS form's destructive button.
                BasicText(
                    "Remove area",
                    Modifier.clickable(role = Role.Button) { removing = true }.reportCard(),
                    style = heading.copy(color = danger))
            }
            if (removing) {
                val dismiss = { removing = false }
                TownDialog(
                    "Remove this area?", dismiss,
                    if (area.parent == 0L) {
                        "This removes the town, its market and all its districts. Roads, buildings and people stay."
                    } else {
                        "This removes the district and its market. Roads, buildings and people stay."
                    },
                ) {
                    DialogButton("Cancel", action = dismiss)
                    DialogButton("Remove area", destructive = true) {
                        dismiss()
                        close()
                        planner.apply(removing = true)
                    }
                }
            }
        } else if (selection != null) {
            val idea = report.region.firstOrNull { it.id == selection.id }?.idea
            val target = idea?.let { report.areas.firstOrNull { area -> area.id == it.target } }
            if (idea != null && target != null) {
                Section("Route to check") {
                    BasicText(idea.text, style = reportBody)
                    ReportButton("Show ${target.name}") { showTown(target.id) }
                }
            }
            Totals(planner, report, selection)
            report.notes.firstOrNull { it.id.toLong() == selection.id }?.let { Connections(it) }
            Region(report, showTown)
        }
    }
}

// A group of rows under a header, with a note below, as an iOS form section.
@Composable
private fun Section(header: String?, footer: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        header?.let { ReportHeader(it) }
        Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(10.dp), content = content)
        footer?.let { BasicText(it, style = reportFootnote) }
    }
}

@Composable
private fun Totals(planner: AreaPlanner, report: AreaReport, area: MapArea) {
    // Typing a name keeps the cells, so the totals stay.
    val data = remember(report, area.id, area.cells) { report.totals(area) }
    Section(
        if (area.parent == 0L) "Town" else "District",
        "Buildings count where their centres fall. Districts set their own speciality. Gold dots mark open markets.",
    ) {
        ReportRow("Residents", data.residents.toString())
        ReportRow("Jobs filled", "${data.jobs} / ${data.places}")
        ReportRow("Shops", data.shops.toString())
        if (data.homes > 0) {
            BasicText(
                "${data.exposed} of ${data.homes} residential buildings face noise or air pollution from nearby businesses.",
                style = reportFootnote)
        }
        if (planner.draft == null) {
            if (area.market == AreaMarket.LOCAL) {
                BasicText(area.market.title, style = reportBody)
            } else {
                ReportRow(area.market.title, "${data.open} open")
            }
            BasicText(area.market.supply, style = reportFootnote)
        }
    }
}

@Composable
private fun Connections(notes: AreaNotes) {
    Section("Across the border", notes.note) {
        if (notes.noBorders.isNotEmpty()) BasicText(notes.noBorders, style = reportBody)
        for (border in notes.borders) {
            Column(Modifier.semantics(mergeDescendants = true) { }, verticalArrangement = Arrangement.spacedBy(5.dp)) {
                BasicText(border.name, style = heading)
                for (count in border.counts) ReportRow(count.label, count.value)
            }
        }
        if (notes.busVisits.isNotEmpty()) BasicText(notes.busVisits, style = reportBody)
    }
}

@Composable
private fun Region(report: AreaReport, showTown: (Long) -> Unit) {
    Section(
        "Regional report",
        "Select a town to see it on the map. Paint around another settlement to compare jobs and visits. Borders do not build homes or create jobs.",
    ) {
        for (row in report.region) {
            val town = report.areas.firstOrNull { it.id == row.id } ?: continue
            Column(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                    .clickable(role = Role.Button) { showTown(row.id) },
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                BasicText(town.name, style = heading, maxLines = 2, overflow = TextOverflow.Ellipsis)
                val market = if (town.market == AreaMarket.LOCAL) "" else " · ${row.open} open"
                BasicText("${row.residents} residents · ${town.market.title}$market", style = reportBody)
                if (row.industry > 0) {
                    BasicText("Industry jobs filled · ${row.filled} / ${row.industry}", style = reportBody)
                }
            }
        }
    }
}
