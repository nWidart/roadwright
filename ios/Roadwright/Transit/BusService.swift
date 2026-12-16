import SwiftUI

struct BusService: View {
    @ObservedObject var session: Session
    @Binding var draft: BusDraft

    private var state: Transit { session.transit }

    var body: some View {
        Section {
            if let plan = state.plan {
                if let issue = plan.problem { Text(issue).foregroundStyle(.red) }
                else if draft.stops.count >= 2 {
                    LabeledContent("Round trip", value: busDuration(plan.seconds))
                    LabeledContent("Workers in reach", value: "\(plan.demand) direct · \(plan.connections) via transfer")
                    LabeledContent("Network coverage", value: "+\(plan.gained) / −\(plan.lost)")
                }
            }
            if draft.stops.count < 2 { Text("Choose at least two stops. Buses return along the same route.") }
            ForEach(draft.stops.indices, id: \.self) { i in
                HStack {
                    Text("\(i + 1)").font(.caption.bold()).frame(width: 26, height: 26)
                        .background(sun, in: Circle())
                    Text(state.stop(draft.stops[i])?.name ?? "New stop")
                    Spacer()
                    Menu {
                        Button("Insert before") { insert(i) }
                        Button("Insert after") { insert(i + 1) }
                        Button("Remove from route", role: .destructive) {
                            draft.remove(i)
                            session.buses(.preview)
                        }
                    } label: { Image(systemName: "ellipsis.circle").frame(width: 44, height: 44) }
                    .accessibilityLabel("Edit stop \(i + 1)")
                }
            }
            Button("Continue on map") { session.transit.page = nil }
        } header: { Text("Route") }

        Section("Service") {
            Picker("Schedule", selection: Binding(
                get: { draft.periods.count },
                set: { count in
                    guard count != draft.periods.count else { return }
                    let starts = [3: [6, 16, 20], 4: [6, 10, 16, 20], 5: [6, 10, 16, 20, 23]]
                    let old = draft.periods
                    draft.fleet = max(1, draft.peak)
                    draft.periods = (starts[count] ?? []).map { hour in
                        let previous = old.last(where: { $0[0] <= hour }) ?? old.last
                        return [hour, previous?[1] ?? draft.fleet]
                    }
                }
            )) {
                Text("All day").tag(0)
                ForEach(3...5, id: \.self) { n in Text("\(n) periods").tag(n) }
            }
            if draft.periods.isEmpty {
                Stepper("Buses · \(draft.fleet)", value: $draft.fleet, in: 1...6)
                if let plan = state.plan, plan.seconds > 0 {
                    LabeledContent("Estimated gap", value: gap(plan.seconds, draft.fleet))
                }
            } else {
                ForEach(draft.periods.indices, id: \.self) { index in
                    period(index)
                }
                Text("Each period runs until the next starts. Set zero buses for time off.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
            Picker("Minimum departure gap", selection: $draft.interval) {
                ForEach([5, 10, 20, 40] as [UInt32], id: \.self) { gap in
                    Text(busDuration(Double(gap))).tag(gap)
                }
            }
        }
        if let plan = state.plan, plan.problem == nil, draft.stops.count >= 2 {
            BusTimetable(draft: $draft, plan: plan, history: draft.id == 0 ? [] : state.history,
                         names: draft.stops.enumerated().map { state.stop($1)?.name ?? "Stop \($0 + 1)" })
        }
    }

    private func gap(_ seconds: Double, _ count: Int) -> String {
        count == 0 ? "Off" : busDuration(max(Double(draft.interval), seconds / Double(count)))
    }

    private func insert(_ index: Int) {
        draft.insertAt = index
        session.transit.page = nil
    }

    private func period(_ i: Int) -> some View {
        let start = i == 0 ? 0 : draft.periods[i - 1][0] + 1
        let end = i + 1 == draft.periods.count ? 23 : draft.periods[i + 1][0] - 1
        let count = draft.periods[i][1]
        return HStack {
            Picker("From", selection: $draft.periods[i][0]) {
                ForEach(start...end, id: \.self) { hour in Text(String(format: "%02d:00", hour)).tag(hour) }
            }.labelsHidden().accessibilityLabel("Start hour")
            Stepper(value: $draft.periods[i][1], in: 0...6) {
                VStack(alignment: .leading) {
                    Text("\(count) bus\(count == 1 ? "" : "es")")
                    if let plan = state.plan, plan.seconds > 0 {
                        Text(gap(plan.seconds, count)).font(.caption)
                    }
                }
            }
        }
    }
}

struct BusPurchase: View {
    @ObservedObject var session: Session
    let draft: BusDraft
    let budget: BusBudget

    var body: some View {
        let line = session.transit.line(draft.id)
        let price = draft.purchase(budget, replacing: line)
        let plan = session.transit.plan
        let valid = draft.peak > 0 && draft.stops.count >= 2 && plan != nil
            && plan?.problem == nil && price <= max(0, budget.cash)
        VStack(spacing: 6) {
            Divider()
            if let line, line.stops != draft.stops {
                Text("Changing stops interrupts current journeys.").font(.footnote)
            }
            HStack {
                VStack(alignment: .leading, spacing: 3) {
                    if line?.paused == true {
                        Text("Assign on resume")
                    } else if budget.free {
                        Text("Free service")
                    } else {
                        Text("\(dollars(price, signed: false)) now · \(dollars(draft.daily(budget.daily), signed: false))/day").bold()
                        Text("\(dollars(budget.cash - price, signed: false)) left").foregroundStyle(price > budget.cash ? .red : ink)
                    }
                    Text("\(draft.peak) required · \(budget.available) spare")
                }.font(.caption)
                Spacer()
                Button {
                    session.buses(.change(draft.service))
                } label: {
                    Text(draft.id == 0 ? "Start line" : "Save changes").bold()
                        .padding(.horizontal, 16).frame(minHeight: 44).background(sun, in: Capsule())
                }
                .buttonStyle(.plain).disabled(!valid).opacity(valid ? 1 : 0.45)
            }.padding(.horizontal).padding(.bottom, 6)
        }.background(paper)
    }
}
