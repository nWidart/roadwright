import SwiftUI

struct AccountsLink: View {
    let session: Session
    @State private var showing = false

    var body: some View {
        Button { showing = true } label: {
            HStack {
                Label("Town accounts", systemImage: "list.bullet.rectangle")
                Spacer()
                Image(systemName: "chevron.right").font(.caption.bold())
            }
            .bold().frame(minHeight: 44).contentShape(Rectangle())
        }
        .sheet(isPresented: $showing) { TownAccounts(session: session) }
    }
}

private struct TownAccounts: View {
    let session: Session
    @Environment(\.dismiss) private var dismiss
    @State private var report: Accounts?
    @State private var failed = false

    var body: some View {
        VStack(spacing: 8) {
            HStack {
                Text("Town accounts").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                Spacer()
                Button("Back") { dismiss() }
                    .buttonStyle(.plain).bold().padding(.horizontal, 16).frame(minHeight: 44)
                    .background(sun, in: Capsule())
            }
            if let report {
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        budget(report)
                        today(report)
                        AccountHistory(report: report)
                        if !report.free { forecast(report.forecast) }
                    }
                    .padding(2).padding(.bottom, 16)
                }
                .scrollBounceBehavior(.basedOnSize)
            } else if failed {
                Text("Couldn’t read this town’s accounts. Close and reopen Town accounts to try again.")
                    .frame(maxHeight: .infinity)
            } else {
                ProgressView().frame(maxHeight: .infinity)
            }
        }
        .padding(.horizontal, 16).padding(.top, 16)
        .foregroundStyle(ink).tint(ink).font(.subheadline).monospacedDigit()
        .preferredColorScheme(.light).presentationBackground(paper)
        .presentationCornerRadius(28).presentationDragIndicator(.visible)
        .task {
            await session.refreshReport {
                do { report = try await session.accounts() }
                catch { failed = true }
            }
        }
    }

    private func budget(_ report: Accounts) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if report.free {
                Text("Free build").font(.headline)
                Text("Roads and buses are free. There’s no midnight payment while free build is on.")
            } else {
                LabeledContent("Budget", value: dollars(report.cash, signed: false)).font(.title3.bold())
                LabeledContent("Forecast per day", value: dollars(report.forecast.operating))
                LabeledContent(report.week < 0 ? "7-day shortfall" : "Cash in 7 days",
                               value: dollars(report.week, signed: false))
                if report.forecast.samples == 0 {
                    Text("Forecast excludes variable income until a full paid day ends.").font(.footnote)
                }
                if report.forecast.operating < 0 {
                    Label("Running costs exceed expected income. Check road upkeep and bus schedules.",
                          systemImage: "exclamationmark.triangle.fill").font(.footnote)
                }
            }
            if report.unfunded > 0 {
                Label("Bus service paused for lack of funds.", systemImage: "bus.fill").bold()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14)
        .background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }

    private func today(_ report: Accounts) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Today so far").font(.headline).accessibilityAddTraits(.isHeader)
            AccountBreakdown(entries: report.today.entries, net: report.todayNet)
            if !report.free {
                Text("Pending until midnight · Grant, worker pay, tolls, taxes and upkeep.")
                    .font(.footnote).foregroundStyle(ink.opacity(0.78)).fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(14).catalogueCard(false)
    }

    private func forecast(_ f: Accounts.Forecast) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            DisclosureGroup {
                VStack(spacing: 8) {
                    LabeledContent("Daily grant", value: dollars(f.base))
                    LabeledContent("On-time workers", value: f.variable(f.workers))
                    LabeledContent("Residential tax", value: dollars(f.assessment.residential))
                    LabeledContent("Commercial tax", value: dollars(f.assessment.commercial))
                    LabeledContent("Deliveries and tolls", value: f.variable(f.deliveries + f.toll))
                    LabeledContent("Fares and funding", value: f.service > 0 ? f.variable(f.transit) : dollars(0))
                    LabeledContent("Scheduled buses", value: dollars(-f.service))
                    LabeledContent("Road upkeep", value: dollars(-f.assessment.maintenance))
                    Divider()
                    Text("Taxes depend on residents and filled jobs in stocked shops. Upkeep follows the value of the road network. Rewards, purchases and repair relief are excluded.")
                        .font(.footnote)
                }
            } label: {
                LabeledContent("Daily forecast", value: dollars(f.operating)).font(.headline).frame(minHeight: 44)
            }
            if f.samples > 0 {
                Text("Variable income uses \(f.samples) recent \(f.samples == 1 ? "day" : "days").").font(.footnote)
            }
        }
        .padding(14).catalogueCard(false)
    }
}

struct AccountBreakdown: View {
    let entries: [AccountEntry]
    let net: Int

    var body: some View {
        VStack(spacing: 8) {
            LabeledContent("Income", value: dollars(entries.income))
            LabeledContent("Expenses", value: dollars(-entries.expenses))
            Divider()
            DisclosureGroup {
                ForEach(entries, id: \.title) { entry in
                    LabeledContent(entry.title, value: dollars(entry.amount)).padding(.vertical, 3)
                }
            } label: {
                LabeledContent("Cash change", value: dollars(net)).bold().frame(minHeight: 44)
            }
        }
    }
}
