package com.playroadwright.accounts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.accounts.AccountEntry
import com.playroadwright.game.accounts.AccountScale
import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.accounts.TownBooks
import com.playroadwright.game.accounts.dollars
import com.playroadwright.ink
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.reportFootnote
import com.playroadwright.progression.reportHeadline
import com.playroadwright.sun

// Up to seven days of statements, as bars to pick a day from, and the
// chosen day in full. Ported from the iOS AccountHistory.
@Composable
internal fun AccountHistory(books: TownBooks, selected: Accounts.Statement?, select: (Int) -> Unit) {
    val report = books.accounts
    var cashChange by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ReportHeader("History")
        val previous = report.previous
        if (selected != null) {
            Segments(cashChange) { cashChange = it }
            Bars(report, selected.day, { if (cashChange) it.net else it.operating }, select)
            Statement(books, selected)
        } else if (previous != null) {
            ReportRow("Day ${previous.day} · Midnight pay", dollars(previous.earned))
            val activity = previous.activity
            val net = previous.net
            if (activity != null && net != null) {
                AccountRows(books.activity(activity) + AccountEntry("Midnight pay", previous.earned))
                AccountTotal("Cash change", net)
            }
            BasicText("This save has no detailed statements. The next one arrives at midnight.", style = reportFootnote)
        } else {
            BasicText("First statement at midnight", style = reportHeadline)
            BasicText("Compare up to seven days of results here.", style = reportBody)
        }
    }
}

// One day in full, in the order of the web.
@Composable
private fun Statement(books: TownBooks, day: Accounts.Statement) {
    val notes = books.notes(day)
    ReportHeader(notes?.title ?: "Day ${day.day}")
    for (entry in books.operating(day)) {
        ReportRow(entry.title, dollars(entry.amount))
        if (entry.title == TownBooks.ON_TIME_WORKERS && !notes?.attendance.isNullOrEmpty()) {
            BasicText(notes.attendance, style = reportFootnote)
        }
    }
    AccountTotal("Operating result", day.operating)
    if (!notes?.comparison.isNullOrEmpty()) BasicText(notes.comparison, style = reportFootnote)
    AccountRows(books.other(day))
    AccountTotal("Cash change", day.net)
}

// Operating or Cash change, as the iOS segmented picker.
@Composable
private fun Segments(cashChange: Boolean, choose: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(ink.copy(alpha = 0.06f), RoundedCornerShape(9.dp)).padding(2.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for ((title, value) in listOf("Operating" to false, "Cash change" to true)) {
            val on = cashChange == value
            BasicText(
                title,
                Modifier.weight(1f).background(if (on) Color.White else Color.Transparent, RoundedCornerShape(7.dp))
                    .selectable(on, role = Role.Tab) { choose(value) }.padding(vertical = 7.dp),
                style = caption.copy(fontWeight = FontWeight.Bold, textAlign = TextAlign.Center))
        }
    }
}

// One bar for each day. Gains rise from zero and losses hang below it, in red.
@Composable
private fun Bars(report: Accounts, selected: Int, result: (Accounts.Statement) -> Int, choose: (Int) -> Unit) {
    val scale = AccountScale(report.days.map(result))
    val scroll = rememberScrollState()
    // Start at the latest day when the bars do not all fit.
    LaunchedEffect(scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
    Row(Modifier.horizontalScroll(scroll)) {
        for (day in report.days) {
            val amount = result(day)
            val length = scale.length(amount).toFloat()
            val zero = scale.zero.toFloat()
            Column(
                Modifier.defaultMinSize(minWidth = 44.dp)
                    .background(if (day.day == selected) sun else Color.Transparent, RoundedCornerShape(10.dp))
                    .selectable(day.day == selected, role = Role.Tab) { choose(day.day) }
                    .clearAndSetSemantics {
                        contentDescription = "Day ${day.day}"
                        stateDescription = dollars(amount)
                    }
                    .padding(vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Canvas(Modifier.width(44.dp).height((AccountScale.HEIGHT + 1).dp)) {
                    val unit = 1.dp.toPx()
                    drawRect(ink.copy(alpha = 0.35f), Offset(0f, zero * unit), Size(size.width, unit))
                    val top = if (amount > 0) zero - length else zero
                    drawRoundRect(
                        if (amount < 0) Color(0.71f, 0.21f, 0.13f) else ink,
                        Offset(size.width / 2 - 10 * unit, top * unit), Size(20 * unit, length * unit),
                        CornerRadius(3 * unit))
                }
                BasicText("${day.day}", style = caption.copy(fontWeight = FontWeight.Bold))
            }
        }
    }
}
