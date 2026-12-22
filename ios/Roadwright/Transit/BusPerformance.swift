import SwiftUI

struct BusPerformance: View {
    @ObservedObject var session: Session
    let line: BusLine
    let report: BusReport
    @Binding var day: UInt32?
    @Environment(\.dynamicTypeSize) private var typeSize

    private var chosen: BusReportDay? { report.days.first { $0.day == day } ?? report.days.last }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            pickers
            Text(report.summary)
            if let chosen {
                if !chosen.money.isEmpty { money(chosen) }
                Text(chosen.moneyNote).font(.footnote)
                ForEach([chosen.trips, report.rules].filter { !$0.isEmpty }, id: \.self) {
                    Text($0).font(.footnote)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 280), spacing: 10, alignment: .top)], spacing: 10) {
                    ForEach(chosen.figures.indices, id: \.self) { chart($0, chosen) }
                }
                Text(chosen.recording).font(.footnote)
                pressure(chosen)
            }
            DisclosureGroup {
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(report.guide, id: \.self) { Text($0) }
                }
                .font(.subheadline).padding(.top, 8).frame(maxWidth: .infinity, alignment: .leading)
            } label: {
                Text("How we count").bold().busRow()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding()
    }

    private var pickers: some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading) { linePicker; dayPicker }
            } else {
                ViewThatFits(in: .horizontal) {
                    HStack { linePicker; dayPicker }
                    VStack(alignment: .leading) { linePicker; dayPicker }
                }
            }
        }
        .buttonStyle(.bordered)
    }

    private var linePicker: some View {
        menu("Bus line", shows: "\(line.id) · \(line.name)", selection: Binding(
            get: { line.id }, set: { session.buses(.inspect(.report($0))) }
        )) {
            ForEach(session.transit.lines) { Text("\($0.id) · \($0.name)").tag($0.id) }
        }
    }

    private var dayPicker: some View {
        menu("Game day", shows: chosen?.title ?? "", selection: Binding(get: { chosen?.day ?? 0 }, set: { choose($0) })) {
            ForEach(report.days, id: \.day) { Text($0.title).tag($0.day) }
        }
    }

    // A picker of its own is only 34 points high.
    private func menu(
        _ title: String, shows value: String, selection: Binding<UInt32>, @ViewBuilder choices: () -> some View
    ) -> some View {
        Menu {
            Picker(title, selection: selection, content: choices)
        } label: {
            HStack(spacing: 4) {
                Text(value).multilineTextAlignment(.leading)
                Image(systemName: "chevron.up.chevron.down").imageScale(.small)
            }
            .frame(minHeight: 30)
        }
        .accessibilityLabel(title).accessibilityValue(value)
    }

    // Today stays open when midnight starts another day.
    private func choose(_ next: UInt32) { day = next == report.days.last?.day ? nil : next }

    private func money(_ day: BusReportDay) -> some View {
        VStack(spacing: 8) {
            ForEach(day.money, id: \.title) { row in
                LabeledContent(row.title) {
                    Text(row.value).bold().foregroundStyle(row.loss ? .red : ink)
                }
            }
        }
        .padding(14).catalogueCard(false)
    }

    private func chart(_ i: Int, _ chosen: BusReportDay) -> some View {
        let figure = chosen.figures[i]
        let peak = report.days.compactMap { $0.figures[i].amount }.max() ?? 0
        return VStack(alignment: .leading, spacing: 4) {
            LabeledContent(figure.title) { Text(figure.value).foregroundStyle(ink) }.font(.headline)
            Text(figure.caption).font(.subheadline)
            if report.days.count > 1 {
                HStack(alignment: .bottom, spacing: 0) {
                    ForEach(report.days, id: \.day) { bar($0, i, peak, $0.day == chosen.day) }
                }
                .dynamicTypeSize(...DynamicTypeSize.xxLarge)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(12).catalogueCard(false)
        .accessibilityElement(children: .contain)
    }

    private func bar(_ day: BusReportDay, _ i: Int, _ peak: Double, _ selected: Bool) -> some View {
        let figure = day.figures[i]
        let today = day.day == report.days.last?.day
        let share = peak > 0 ? (figure.amount ?? 0) / peak : 0
        return Button { choose(day.day) } label: {
            VStack(spacing: 3) {
                Text(figure.short).font(.caption).lineLimit(1).minimumScaleFactor(0.6)
                RoundedRectangle(cornerRadius: 3).fill(Color(line.color))
                    .frame(width: 20, height: share > 0 ? max(2, 54 * share) : 0)
                    .frame(height: 54, alignment: .bottom)
                Rectangle().fill(ink.opacity(0.35)).frame(height: 1)
                Text("\(day.day)" + (day.partial || today ? "*" : "")).font(.caption.bold())
            }
            .frame(maxWidth: .infinity).padding(.vertical, 5)
            .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 10))
            .contentShape(Rectangle())
        }
        .buttonStyle(CardPress())
        .accessibilityLabel("\(day.title), \(figure.title)")
        .accessibilityValue(figure.amount == nil ? "unavailable" : figure.value)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func pressure(_ day: BusReportDay) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Stop pressure · Day \(day.day)").font(.headline).accessibilityAddTraits(.isHeader)
            if !day.noPressure.isEmpty { Text(day.noPressure) }
            ForEach(day.pressure, id: \.number) { stop in
                Button {
                    session.transit.focus = line.id
                    session.showOnMap(CGPoint(x: CGFloat(stop.x), y: CGFloat(stop.y)), zoom: 2)
                } label: {
                    HStack(alignment: .top, spacing: 10) {
                        Text("\(stop.number)").font(.caption.bold()).foregroundStyle(.white)
                            .frame(minWidth: 26, minHeight: 26).background(Color(line.color), in: Capsule())
                        VStack(alignment: .leading, spacing: 3) {
                            Text(stop.name).font(.headline)
                            Text(stop.detail).font(.subheadline)
                            Text("Find stop").font(.subheadline.bold()).underline()
                        }
                        .multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    .padding(12).catalogueCard(false).contentShape(Rectangle())
                }
                .buttonStyle(CardPress())
            }
        }
    }
}
