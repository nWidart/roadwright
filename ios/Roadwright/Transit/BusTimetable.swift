import Charts
import SwiftUI

struct BusTimetable: View {
    @Binding var draft: BusDraft
    let plan: BusPlan
    let schedule: BusSchedule
    // The hour on the town clock.
    let now: Int
    let names: [String]
    @State private var reverse = false
    @State private var hour: Int?
    @ScaledMetric private var rowHeight: CGFloat = 40
    @ScaledMetric private var column: CGFloat = 58
    @ScaledMetric private var chartHeight: CGFloat = 110

    var body: some View {
        Section("Hourly demand") {
            let empty = !schedule.noDemand.isEmpty
            Text(hour.flatMap { schedule.hours.indices.contains($0) ? schedule.hours[$0].reading : nil }
                 ?? (empty ? schedule.noDemand : schedule.legend))
            if !empty { chart }
            if draft.periods.isEmpty {
                Text("Choose 3 to 5 periods to match buses to demand.").font(.footnote)
            } else {
                Button("Match demand") {
                    draft.matchDemand(schedule.hours.map { Int($0.demand) }, seconds: plan.seconds)
                }
                .disabled(empty)
                .accessibilityHint("Spreads the current peak fleet across periods by demand")
            }
        }
        Section {
            Picker("Direction", selection: $reverse) {
                Text("To \(names[names.count - 1])").tag(false)
                Text("To \(names[0])").tag(true)
            }
            let trips = BusTrips(draft, plan, names: names, returning: reverse)
            if trips.times.isEmpty { Text("No departures in this direction.") } else { table(trips) }
        } header: {
            Text("Projected times")
        } footer: {
            Text("From the first period of the day. Traffic and returning buses can change these times.")
        }
    }

    private var chart: some View {
        Chart(schedule.hours.indices, id: \.self) { i in
            bar(i)
        }
        .chartXScale(domain: 0...24)
        .chartXAxis {
            AxisMarks(values: [0, 6, 12, 18, 24]) { mark in
                AxisGridLine()
                AxisValueLabel(String(format: "%02d", mark.as(Int.self) ?? 0))
            }
        }
        .chartOverlay { proxy in
            GeometryReader { area in
                Rectangle().fill(.clear).contentShape(Rectangle())
                    .onTapGesture { point in
                        guard let plot = proxy.plotFrame else { return }
                        let x: Double? = proxy.value(atX: point.x - area[plot].minX)
                        hour = x.map { min(23, max(0, Int($0))) }
                    }
            }
            .accessibilityHidden(true)
        }
        .frame(height: min(220, chartHeight))
    }

    // The hours of the period that runs now stand out.
    private func bar(_ i: Int) -> some ChartContent {
        let start = Double(i) + 0.1
        let reading = schedule.hours[i]
        return RectangleMark(xStart: .value("Hour", start), xEnd: .value("Hour", start + 0.8),
                             yStart: .value("Demand", 0.0), yEnd: .value("Demand", Double(reading.demand)))
            .foregroundStyle(Color(paint(busColours[i == hour ? 2 : draft.colour])))
            .opacity(i == hour || reading.period == schedule.hours[now].period ? 1 : 0.45)
            .accessibilityLabel(reading.reading)
    }

    // The names stay while the trips move sideways.
    private func table(_ trips: BusTrips) -> some View {
        HStack(alignment: .top, spacing: 8) {
            VStack(alignment: .leading, spacing: 0) {
                Text("Stop").bold().frame(height: rowHeight)
                ForEach(trips.stops.indices, id: \.self) { i in
                    Text(trips.stops[i]).lineLimit(2).minimumScaleFactor(0.6).frame(height: rowHeight)
                }
            }
            .frame(maxWidth: 130, alignment: .leading).accessibilityHidden(true)
            ScrollView(.horizontal) {
                LazyHStack(spacing: 0) {
                    ForEach(trips.times.indices, id: \.self) { i in
                        VStack(spacing: 0) {
                            Text("Trip \(i + 1)").bold().frame(height: rowHeight)
                            ForEach(trips.times[i].indices, id: \.self) { row in
                                Text(trips.times[i][row]).frame(height: rowHeight)
                            }
                        }
                        .lineLimit(1).minimumScaleFactor(0.7).frame(width: column)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("Trip \(i + 1)")
                        .accessibilityValue(zip(trips.stops, trips.times[i]).map { "\($0) \($1)" }.joined(separator: ", "))
                    }
                }
            }
            .frame(height: rowHeight * CGFloat(names.count + 1))
        }
        .font(.subheadline)
    }
}
