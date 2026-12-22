import SwiftUI

// The town now, in four numbers. Each row is a button for the map layer that
// shows where its number comes from, as on the web.
struct TownNumbers: View {
    let vitals: [TownVital]
    let shown: MapLayer?
    let show: (TownVital) -> Void
    @Environment(\.dynamicTypeSize) private var typeSize
    // Room for "156 cars", so that the lines stand in one column.
    @ScaledMetric(relativeTo: .headline) private var valueWidth: CGFloat = 66

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(vitals, id: \.title) { vital in
                let on = shown != nil && shown == MapLayer(vital.layer)
                Button { show(vital) } label: { row(vital, on: on) }
                    .accessibilityLabel([vital.title, vital.value, vital.note].filter { !$0.isEmpty }.joined(separator: ", "))
                    .accessibilityHint(on ? "Hide on the map" : "Show on the map")
                    .accessibilityAddTraits(on ? .isSelected : [])
            }
            Text("Tap a number to show it on the map.")
                .font(.footnote).foregroundStyle(ink.opacity(0.78))
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 10).padding(.bottom, 6)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(4).catalogueCard(false)
    }

    private func row(_ vital: TownVital, on: Bool) -> some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 4) {
                    words(vital, on: on)
                    HStack {
                        value(vital)
                        Spacer(minLength: 8)
                        layers(on)
                    }
                }
            } else {
                HStack(spacing: 12) {
                    words(vital, on: on).frame(maxWidth: .infinity, alignment: .leading)
                    // Large text needs all the room there is, as on the web.
                    if !vital.trend.isEmpty && typeSize < .xxLarge {
                        TrendLine(lines: vital.trend)
                            .stroke(ink, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                            .frame(width: 60, height: 22)
                    }
                    value(vital).fixedSize().frame(minWidth: valueWidth, alignment: .trailing).layoutPriority(1)
                    layers(on)
                }
            }
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, 10).padding(.vertical, 6)
        .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
        .background(on ? sun.opacity(0.28) : .clear, in: RoundedRectangle(cornerRadius: 12))
        .overlay { if on { RoundedRectangle(cornerRadius: 12).stroke(ink, lineWidth: 2) } }
        .contentShape(Rectangle())
    }

    private func words(_ vital: TownVital, on: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(vital.title).bold()
            if !vital.note.isEmpty { Text(vital.note).font(.footnote) }
            if on { Text("On the map. Tap to hide.").font(.footnote.bold()) }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    private func value(_ vital: TownVital) -> some View {
        Text(vital.value).font(.headline)
    }

    private func layers(_ on: Bool) -> some View {
        Image(systemName: on ? "square.3.layers.3d.top.filled" : "square.3.layers.3d")
            .font(.body.bold()).opacity(on ? 1 : 0.6)
    }
}

// Rust gives points from 0 to 1, with a gap wherever there was no reading.
private struct TrendLine: Shape {
    let lines: [[TrendPoint]]

    func path(in rect: CGRect) -> Path {
        var path = Path()
        for line in lines {
            let points = line.map {
                CGPoint(x: rect.minX + CGFloat($0.x) * rect.width, y: rect.minY + CGFloat($0.y) * rect.height)
            }
            path.addLines(points)
            // A reading on its own shows as a dot.
            if points.count == 1 { path.addLine(to: points[0]) }
        }
        return path
    }
}

// Only for towns without city levels. The goals say more in the others.
struct GrowthCard: View {
    let growth: GrowthNotes

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(growth.title).font(.headline).accessibilityAddTraits(.isHeader)
            Text(growth.pace)
            if !growth.sum.isEmpty { Text(growth.sum).font(.footnote) }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }
}

// How the last day went. Late workers are the money that traffic costs.
struct LastDayCard: View {
    let day: LastDay
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !day.title.isEmpty {
                row(Text(day.title).font(.headline), Text(day.day)).accessibilityAddTraits(.isHeader)
                row(Text("Operating result"),
                    Text(day.result).font(.headline).foregroundStyle(day.loss ? GoalTone.warning.color : ink))
            }
            if !day.onTime.isEmpty {
                row(Text("Workers on time"), Text(day.onTime).font(.headline))
                ProgressView(value: day.share).tint(ink).accessibilityHidden(true)
            }
            if !day.note.isEmpty { Text(day.note).font(.footnote) }
            if !day.warning.isEmpty {
                Label(day.warning, systemImage: "bus.fill").font(.footnote.bold()).foregroundStyle(GoalTone.warning.color)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }

    // The largest text sizes leave no room for two columns.
    private func row(_ name: some View, _ value: some View) -> some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 2) { name; value }
            } else {
                HStack(alignment: .firstTextBaseline) { name; Spacer(); value }
            }
        }
        .accessibilityElement(children: .combine)
    }
}
