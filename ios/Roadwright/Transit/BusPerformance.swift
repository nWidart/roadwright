import Charts
import SwiftUI

struct BusPerformance: View {
    let history: [BusDay]
    @State private var day: Int?

    var body: some View {
        if let report = history.first(where: { $0.day == day }) ?? history.last {
            Section("Performance") {
                Chart(history, id: \.day) { record in
                    BarMark(x: .value("Day", String(record.day)), y: .value("Completed trips", record.completed))
                        .foregroundStyle(record.day == report.day ? sun : ink)
                }
                .frame(height: 110).accessibilityLabel("Completed trips by day")
                Picker("Day", selection: Binding(get: { report.day }, set: { day = $0 })) {
                    ForEach(history, id: \.day) { entry in
                        Text("\(entry.day)" + (entry.day == history.last?.day ? " so far" : entry.partial ? " partial" : "")).tag(entry.day)
                    }
                }
                LabeledContent("Completed trips", value: "\(report.completed)")
                LabeledContent("Boardings", value: "\(report.boarded)")
                LabeledContent("Transfers", value: "\(report.connections)")
                LabeledContent("Missed connections", value: "\(report.missedConnections)")
                LabeledContent("Left behind", value: "\(report.left)")
                LabeledContent("Average wait", value: report.avgWait.map(busDuration) ?? "—")
                LabeledContent("Full departures", value: "\(report.full) / \(report.departures)")
                LabeledContent("Gave up waiting", value: "\(report.missed)")
                if let cars = report.cars { LabeledContent("Est. car trips avoided", value: "\(cars)") }
                if let fares = report.fares, let funding = report.funding, let costs = report.costs {
                    if report.partialFinances { Text("Partial financial records").font(.caption) }
                    LabeledContent("Fares", value: dollars(fares))
                    LabeledContent("Funding", value: dollars(funding))
                    LabeledContent("Running costs", value: dollars(-costs))
                    LabeledContent("Operating result", value: dollars(fares + funding - costs)).bold()
                }
            }
        }
    }
}
