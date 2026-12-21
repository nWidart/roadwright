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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.accounts.AccountEntry
import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.expenses
import com.playroadwright.game.accounts.income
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
    var report by remember { mutableStateOf<Accounts?>(null) }
    var failed by remember { mutableStateOf(false) }
    LaunchedEffect(progress) {
        progress.refreshReport {
            try {
                report = progress.accounts()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                failed = true
            }
        }
    }
    ReportSheet("Town accounts", "Back", back) {
        val current = report
        when {
            current != null -> {
                Budget(current)
                Today(current)
                AccountHistory(current)
                if (!current.free) Forecast(current.forecast)
            }
            failed -> BasicText(
                "Couldn’t read this town’s accounts. Close and reopen Town accounts to try again.", style = reportBody)
            else -> Box(Modifier.fillMaxWidth().height(120.dp))
        }
    }
}

@Composable
private fun Budget(report: Accounts) {
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (report.free) {
            ReportHeader("Free build")
            BasicText("Roads and buses are free. There’s no midnight payment while free build is on.", style = reportBody)
        } else {
            ReportRow("Budget", dollars(report.cash, signed = false), style = heading.copy(fontSize = 20.sp))
            ReportRow("Forecast per day", dollars(report.forecast.operating))
            ReportRow(
                if (report.week < 0) "7-day shortfall" else "Cash in 7 days", dollars(report.week, signed = false))
            if (report.forecast.samples == 0) {
                BasicText("Forecast excludes variable income until a full paid day ends.", style = reportFootnote)
            }
            if (report.forecast.operating < 0) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    GlyphImage(ProgressGlyphs.WARNING, size = 16.dp)
                    BasicText(
                        "Running costs exceed expected income. Check road upkeep and bus schedules.",
                        style = reportFootnote)
                }
            }
        }
        if (report.unfunded > 0) BasicText("Bus service paused for lack of funds.", style = heading)
    }
}

@Composable
private fun Today(report: Accounts) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader("Today so far")
        AccountBreakdown(report.today.entries, report.todayNet)
        if (!report.free) {
            BasicText(
                "Pending until midnight · Grant, worker pay, tolls, taxes and upkeep.",
                style = reportFootnote.copy(color = ink.copy(alpha = 0.78f)))
        }
    }
}

@Composable
private fun Forecast(f: Accounts.Forecast) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportDisclosure({ ReportRow("Daily forecast", dollars(f.operating), this, reportHeadline) }) {
            ReportRow("Daily grant", dollars(f.base))
            ReportRow("On-time workers", f.variable(f.workers))
            ReportRow("Residential tax", dollars(f.assessment.residential))
            ReportRow("Commercial tax", dollars(f.assessment.commercial))
            ReportRow("Deliveries and tolls", f.variable(f.deliveries + f.toll))
            ReportRow("Fares and funding", if (f.service > 0) f.variable(f.transit) else dollars(0))
            ReportRow("Scheduled buses", dollars(-f.service))
            ReportRow("Road upkeep", dollars(-f.assessment.maintenance))
            Divider()
            BasicText(
                "Taxes depend on residents and filled jobs in stocked shops. Upkeep follows the value of the road " +
                    "network. Rewards, purchases and repair relief are excluded.",
                style = reportFootnote)
        }
        if (f.samples > 0) {
            BasicText(
                "Variable income uses ${f.samples} recent ${if (f.samples == 1) "day" else "days"}.",
                style = reportFootnote)
        }
    }
}

// Income, expenses and the cash change, which opens to every payment.
@Composable
internal fun AccountBreakdown(entries: List<AccountEntry>, net: Int) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportRow("Income", dollars(entries.income))
        ReportRow("Expenses", dollars(-entries.expenses))
        Divider()
        ReportDisclosure({ ReportRow("Cash change", dollars(net), this, heading) }) {
            for (entry in entries) ReportRow(entry.title, dollars(entry.amount))
        }
    }
}
