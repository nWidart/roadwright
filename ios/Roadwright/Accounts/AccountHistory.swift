import SwiftUI

struct AccountHistory: View {
    let report: Accounts
    @State private var selectedDay: Int?
    @State private var cashChange = false

    private var selected: Accounts.Statement? {
        report.days.first { $0.day == selectedDay } ?? report.days.last
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("History").font(.headline).accessibilityAddTraits(.isHeader)
            if let selected {
                Picker("Daily result", selection: $cashChange) {
                    Text("Operating").tag(false)
                    Text("Cash change").tag(true)
                }
                .pickerStyle(.segmented).labelsHidden()
                bars(selected.day)
                let notes = report.notes(for: selected.day)
                if let warning = notes?.warning, !warning.isEmpty {
                    Label(warning, systemImage: "exclamationmark.triangle.fill").font(.footnote)
                }
                Text(notes?.title ?? "Day \(selected.day)")
                    .font(.headline).accessibilityAddTraits(.isHeader)
                LabeledContent("On-time workers", value: dollars(selected.workers))
                note(notes?.attendance)
                LabeledContent("Operating result", value: dollars(selected.operating))
                note(notes?.comparison)
                AccountBreakdown(entries: selected.entries, net: selected.net)
                if selected.relief > 0 {
                    Text("Repair relief covered \(dollars(selected.relief, signed: false)) of road upkeep.")
                        .font(.footnote)
                }
            } else if let previous = report.previous {
                LabeledContent("Day \(previous.day) · Midnight pay", value: dollars(previous.earned))
                if let activity = previous.activity, let net = previous.net {
                    AccountBreakdown(entries: activity.entries + [
                        AccountEntry(title: "Midnight pay", amount: previous.earned)
                    ], net: net)
                }
                Text("This save has no detailed statements. The next one arrives at midnight.").font(.footnote)
            } else {
                Text("First statement at midnight. Compare up to seven days here.")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }

    @ViewBuilder private func note(_ text: String?) -> some View {
        if let text, !text.isEmpty {
            Text(text).font(.footnote).fixedSize(horizontal: false, vertical: true)
        }
    }

    private func result(_ day: Accounts.Statement) -> Int {
        cashChange ? day.net : day.operating
    }

    private func bars(_ selected: Int) -> some View {
        let scale = AccountScale(report.days.map(result))
        let chart = HStack(spacing: 0) {
            ForEach(report.days, id: \.day) { day in
                let amount = result(day)
                let length = scale.length(amount)
                Button { selectedDay = day.day } label: {
                    VStack(spacing: 4) {
                        ZStack(alignment: .top) {
                            Rectangle().fill(ink.opacity(0.35)).frame(height: 1).offset(y: scale.zero)
                            RoundedRectangle(cornerRadius: 3)
                                .fill(amount < 0 ? Color(red: 0.71, green: 0.21, blue: 0.13) : ink)
                                .frame(width: 20, height: length)
                                .offset(y: scale.zero - (amount > 0 ? length : 0))
                        }
                        .frame(height: AccountScale.height + 1, alignment: .top)
                        Text(day.day.formatted()).font(.caption.bold())
                    }
                    .frame(minWidth: 44).padding(.vertical, 6)
                    .background(day.day == selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 10))
                    .contentShape(Rectangle())
                }
                .buttonStyle(CardPress())
                .accessibilityLabel("Day \(day.day)")
                .accessibilityValue(dollars(amount))
                .accessibilityAddTraits(day.day == selected ? .isSelected : [])
            }
        }
        return ViewThatFits(in: .horizontal) {
            chart
            ScrollView(.horizontal) { chart }
                .defaultScrollAnchor(.trailing)
        }
    }
}
