import Charts
import SwiftUI

struct BusTimetable: View {
    @Binding var draft: BusDraft
    let plan: BusPlan
    let history: [BusDay]
    let names: [String]
    @State private var reverse = false
    @State private var index = 0

    var body: some View {
        let riders = (0..<24).map { hour in
            history.reduce(0) { $0 + $1.hourly[hour][0] + $1.hourly[hour][1] }
        }
        let measured = riders.contains(where: { $0 > 0 })
        let demand = measured ? riders : plan.shifts
        Section("Demand by hour") {
            Chart(demand.indices, id: \.self) { hour in
                BarMark(x: .value("Hour", hour), y: .value("Workers", demand[hour]))
                    .foregroundStyle(ink)
            }.frame(height: 100)
            Text(measured ? "Boardings and missed trips over \(history.count) days" : "Estimated shift starts and ends in reach")
                .font(.footnote)
            if !draft.periods.isEmpty {
                Button("Match demand") { draft.matchDemand(demand, seconds: plan.seconds) }
                    .disabled(demand.max() == 0)
            }
        }
        Section("Projected timetable") {
            Picker("Direction", selection: $reverse) {
                Text("Outbound").tag(false)
                Text("Return").tag(true)
            }.pickerStyle(.segmented)
            let trips = draft.departures(plan, offset: reverse ? plan.times.last ?? 0 : 0)
            if trips.isEmpty { Text("No departures") }
            else {
                let current = min(index, trips.count - 1)
                Stepper("Trip \(current + 1) of \(trips.count)",
                    value: Binding(get: { current }, set: { index = $0 }), in: 0...(trips.count - 1))
                ForEach(names.indices, id: \.self) { i in
                    let offset = reverse ? names.count - 1 : 0
                    let seconds = plan.legs.dropFirst(offset).prefix(i).reduce(0, +)
                    let minute = Int((trips[current] + seconds * 6).rounded()) % 1440
                    LabeledContent(names[reverse ? names.count - i - 1 : i],
                        value: String(format: "%02d:%02d", minute / 60, minute % 60))
                }
            }
        }
    }
}
