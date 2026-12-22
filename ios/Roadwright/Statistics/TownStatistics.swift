import SwiftUI

// Where the player goes from the statistics.
private enum StatisticsTarget { case layer(MapLayer), buses }

struct StatisticsLink: View {
    let session: Session
    let closeParent: () -> Void
    @State private var showing = false
    @State private var target: StatisticsTarget?

    var body: some View {
        Button { showing = true } label: {
            HStack {
                Label("Statistics", systemImage: "chart.xyaxis.line").lineLimit(1).minimumScaleFactor(0.6)
                Spacer()
                Image(systemName: "chevron.right").font(.caption.bold())
            }
            .font(.subheadline.bold()).frame(minHeight: 44).contentShape(Rectangle())
        }
        .sheet(isPresented: $showing, onDismiss: {
            if let target {
                switch target {
                case .layer(let layer): session.showLayer(layer)
                case .buses: session.buses(.performance)
                }
                self.target = nil
                closeParent()
            }
        }) {
            TownStatistics(session: session, target: $target)
        }
    }
}

private struct TownStatistics: View {
    let session: Session
    @Binding var target: StatisticsTarget?
    @Environment(\.dismiss) private var dismiss
    @State private var history: [TownReading] = []
    @State private var hours = 24
    @State private var selection: Int?

    var body: some View {
        VStack(spacing: 6) {
            HStack {
                Text("Town statistics").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                Spacer()
                Button("Done") { dismiss() }
                    .bold().padding(.horizontal, 16).frame(minHeight: 44).background(sun, in: Capsule())
            }
            if !history.isEmpty {
                let range = ReadingWindow(history, hours: hours, selection: selection)
                HStack {
                    Text(range.samples[range.index].clock).bold()
                    Spacer()
                    Picker("Time range", selection: $hours) {
                        ForEach([6, 12, 24], id: \.self) { Text("\($0) h").tag($0) }
                    }
                    .pickerStyle(.segmented).labelsHidden().frame(maxWidth: 210)
                    .onChange(of: hours) { selection = nil }
                }
                if range.last > 0 {
                    Slider(value: Binding(get: { Double(range.index) }, set: { selection = Int($0.rounded()) }),
                        in: 0...Double(range.last), step: 1)
                        .accessibilityLabel("Reading time").accessibilityValue(range.samples[range.index].clock)
                    HStack {
                        Text(range.samples[0].clock)
                        Spacer()
                        Text(range.samples[range.last].clock)
                    }.font(.caption)
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(range.last == 0
                            ? "First reading this session. Play for 30 game minutes to add a point."
                            : "Every 30 game minutes this session. Tap a chart or move the slider to compare.")
                            .font(.caption)
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 240), spacing: 10)], spacing: 10) {
                            ForEach(Metric.allCases, id: \.self) { metric in
                                ReadingChart(metric: metric, range: range, selection: $selection)
                            }
                        }
                        Text("Trips include deliveries. Queues count vehicles below 1 m/s with a turn ahead.")
                            .font(.caption)
                        Text("View on map").font(.headline)
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 122))]) {
                            ForEach([MapLayer.flow, .usage, .mood, .demand], id: \.self) { layer in
                                leave(layer.title, to: .layer(layer))
                            }
                        }
                        leave("Bus performance", to: .buses)
                    }.padding(.vertical, 10)
                }
            } else {
                ProgressView().frame(maxHeight: .infinity)
            }
        }
        .padding(.horizontal, 16).padding(.top, 12)
        .foregroundStyle(ink).tint(ink).font(.subheadline).monospacedDigit().buttonStyle(.plain)
        .presentationBackground(paper).presentationCornerRadius(28).presentationDragIndicator(.visible)
        .task(id: selection == nil) {
            // Keep the selected reading still while the day rolls forward.
            guard selection == nil else { return }
            await session.refreshReport {
                let readings = await session.statistics()
                guard !Task.isCancelled else { return }
                history = readings
            }
        }
    }
}

private extension TownStatistics {
    func leave(_ title: String, to place: StatisticsTarget) -> some View {
        Button { target = place; dismiss() } label: {
            Text(title).bold().frame(maxWidth: .infinity, minHeight: 44)
                .background(sun, in: Capsule()).contentShape(Rectangle())
        }
    }
}

private enum Metric: String, CaseIterable {
    case trips = "Average trip time"
    case queues = "In queues"
    case money = "Town budget"
    case happiness = "Happiness"
    case people = "Population"
    case vehicles = "Vehicles on the road"

    // Use the web chart colours so each series is easy to spot.
    var color: Color {
        let rgb = switch self {
        case .trips: 0x245fb4
        case .queues: 0xa53d2a
        case .money: 0x187054
        case .happiness: 0x77449d
        case .people: 0x875413
        case .vehicles: 0x14657c
        }
        return Color(uiColor: paint(rgb))
    }

    func value(_ sample: TownReading) -> Double? {
        switch self {
        case .trips: sample.trips
        case .queues: Double(sample.queues)
        case .money: Double(sample.money)
        case .happiness: sample.happiness
        case .people: Double(sample.people)
        case .vehicles: Double(sample.vehicles)
        }
    }

    func format(_ value: Double?) -> String {
        guard let value else { return self == .trips ? "No completed trips" : "No residents" }
        switch self {
        case .trips: return value.formatted() + " s"
        case .queues: return value.formatted() + (value == 1 ? " vehicle" : " vehicles")
        case .money: return dollars(value, signed: false)
        case .happiness: return value.formatted() + "%"
        default: return value.formatted()
        }
    }
}

private struct ReadingChart: View {
    let metric: Metric
    let range: ReadingWindow
    @Binding var selection: Int?

    var body: some View {
        let values = range.samples.map(metric.value)
        let graph = HistoryPlot(values)
        VStack(alignment: .leading, spacing: 4) {
            Text(metric.rawValue).font(.subheadline.bold())
            Text(metric.format(values[range.index])).font(.title3.bold()).foregroundStyle(metric.color)
            if let low = graph.low, let high = graph.high {
                plot(graph)
                Text(range.last == 0 ? "First reading" : low == high && !values.contains(nil)
                    ? "Steady" : "Low \(metric.format(low)) · High \(metric.format(high))")
            } else {
                Text("No readings in this period").frame(minHeight: 60)
            }
        }
        .font(.caption).frame(maxWidth: .infinity, alignment: .leading)
        .padding(12).background(metric.color.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
        .accessibilityElement(children: .combine)
    }

    private func plot(_ graph: HistoryPlot) -> some View {
        GeometryReader { proxy in
            Canvas { context, size in
                let area = CGRect(origin: .zero, size: size).insetBy(dx: 5, dy: 5)
                for y in [area.minY, area.midY, area.maxY] {
                    let guide = CGRect(x: area.minX, y: y, width: area.width, height: 1)
                    context.fill(Path(guide), with: .color(ink.opacity(0.18)))
                }
                let x = area.minX + range.fraction * area.width
                var cursor = Path()
                cursor.move(to: CGPoint(x: x, y: 0))
                cursor.addLine(to: CGPoint(x: x, y: size.height))
                context.stroke(cursor, with: .color(ink.opacity(0.7)), style: StrokeStyle(dash: [3, 2]))
                for line in graph.lines {
                    var path = Path()
                    for (i, point) in line.enumerated() {
                        let p = CGPoint(x: area.minX + point.x * area.width, y: area.minY + point.y * area.height)
                        if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
                        let active = abs(p.x - x) < 0.1
                        if active || line.count == 1 {
                            let radius: CGFloat = active ? 5 : 2
                            let dot = CGRect(origin: p, size: .zero).insetBy(dx: -radius, dy: -radius)
                            context.fill(Path(ellipseIn: dot), with: .color(metric.color))
                        }
                    }
                    context.stroke(path, with: .color(metric.color), style: StrokeStyle(lineWidth: 2, lineJoin: .round))
                }
            }
            .contentShape(Rectangle())
            .onTapGesture { point in selection = range.nearest((point.x - 5) / max(1, proxy.size.width - 10)) }
            .simultaneousGesture(DragGesture().onChanged { drag in
                guard abs(drag.translation.width) > abs(drag.translation.height) else { return }
                selection = range.nearest((drag.location.x - 5) / max(1, proxy.size.width - 10))
            })
        }.frame(height: 60)
    }
}
