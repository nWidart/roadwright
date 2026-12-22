package com.playroadwright.accounts

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.accounts.AccountEntry
import com.playroadwright.game.accounts.TownBooks
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.progression.Progress
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.progression.ReportDisclosure
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.ReportSheet
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.reportFootnote
import com.playroadwright.progression.reportHeadline
import com.playroadwright.progression.sunCard
import com.playroadwright.shared.Divider
import com.playroadwright.shared.GlyphImage
import kotlin.coroutines.cancellation.CancellationException

// The town's money: today so far, the last seven days and the forecast.
// It opens from the overview, and Back goes back there. Ported from the
// iOS TownAccounts.
@Composable
internal fun TownAccounts(progress: Progress, back: () -> Unit) {
    BackHandler(onBack = back)
    var books by remember { mutableStateOf<TownBooks?>(null) }
    var day by rememberSaveable { mutableStateOf<Int?>(null) }
    var failed by remember { mutableStateOf(false) }
    LaunchedEffect(progress) {
        progress.refreshReport {
            try {
                books = progress.books()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                failed = true
            }
        }
    }
    ReportSheet("Town accounts", "Back", back) {
        val current = books
        when {
            current != null -> {
                // The day the history shows. The warning speaks of it too.
                val report = current.accounts
                val selected = report.days.firstOrNull { it.day == day } ?: report.days.lastOrNull()
                Budget(current, current.warning(selected))
                Today(current)
                AccountHistory(current, selected) { day = it }
                if (!report.free) Forecast(current)
            }
            failed -> BasicText(
                "Couldn’t read this town’s accounts. Close and reopen Town accounts to try again.", style = reportBody)
            else -> Box(Modifier.fillMaxWidth().height(120.dp))
        }
    }
}

@Composable
private fun Budget(books: TownBooks, warning: String) {
    val report = books.accounts
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (report.free) {
            ReportHeader("Free build")
            BasicText("Roads and buses are free. There’s no midnight payment while free build is on.", style = reportBody)
        } else {
            ReportRow("Budget", dollars(report.cash, signed = false), style = heading.copy(fontSize = 20.sp))
            ReportRow("Forecast per day", dollars(report.forecast.operating))
            ReportRow(books.notes.weekTitle, dollars(books.notes.week, signed = false))
            if (warning.isNotEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    GlyphImage(ProgressGlyphs.WARNING, size = 16.dp)
                    BasicText(warning, style = reportFootnote)
                }
            }
        }
        if (report.unfunded > 0) BasicText("Bus service paused for lack of funds.", style = heading)
    }
}

@Composable
private fun Today(books: TownBooks) {
    val report = books.accounts
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader("Today so far")
        AccountRows(books.activity(report.today))
        AccountTotal("Cash change so far", report.todayNet)
        if (!report.free) {
            BasicText(
                "Taxes, commuter income and upkeep settle at midnight.",
                style = reportFootnote.copy(color = ink.copy(alpha = 0.78f)))
        }
    }
}

@Composable
private fun Forecast(books: TownBooks) {
    val f = books.accounts.forecast
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportDisclosure({ ReportRow("Daily forecast", dollars(f.operating), this, reportHeadline) }) {
            ReportRow("Daily grant", dollars(f.base))
            ReportRow("On-time workers", dollars(f.workers))
            ReportRow("Residential tax", dollars(f.assessment.residential))
            ReportRow("Commercial tax", dollars(f.assessment.commercial))
            ReportRow("Deliveries and tolls", dollars(f.deliveries + f.toll))
            ReportRow("Fares and transit funding", dollars(f.transit))
            ReportRow("Scheduled buses", dollars(-f.service))
            ReportRow("Road upkeep", dollars(-f.assessment.maintenance))
            AccountTotal("Operating result", f.operating)
        }
        BasicText(books.notes.forecast, style = reportFootnote)
        ReportDisclosure({ BasicText("What changes the balance?", this, style = reportHeadline) }) {
            for (rule in books.notes.rules) BasicText(rule, style = reportBody)
        }
    }
}

@Composable
internal fun AccountRows(entries: List<AccountEntry>) {
    for (entry in entries) ReportRow(entry.title, dollars(entry.amount))
}

// A sum under its rows, with a line above it.
@Composable
internal fun AccountTotal(title: String, amount: Int) = AccountTotal(title, dollars(amount))

@Composable
private fun AccountTotal(title: String, amount: Double) = AccountTotal(title, dollars(amount))

@Composable
private fun AccountTotal(title: String, amount: String) {
    Divider()
    ReportRow(title, amount, style = heading)
}
