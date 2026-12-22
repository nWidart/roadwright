import SwiftUI

struct BusService: View {
    @ObservedObject var session: Session
    // Only the hours and the buses, for a line that keeps its route.
    let scheduling: Bool
    @Binding var draft: BusDraft
    @State private var byGap = false

    private var state: Transit { session.transit }
    private var running: Bool { draft.stops.count >= 2 && state.plan != nil && state.plan?.problem == nil }

    var body: some View {
        Group {
            if scheduling {
                Section {
                    LabeledContent(draft.name, value: "\(draft.stops.count) stops")
                    if let plan = state.plan { LabeledContent("Round trip", value: busDuration(plan.seconds)) }
                }
            } else {
                label
                route
            }
            service
            if running, let plan = state.plan, let schedule = state.schedule {
                BusTimetable(draft: $draft, plan: plan, schedule: schedule, now: session.hour,
                             names: draft.stops.enumerated().map { state.stop($1)?.name ?? "Stop \($0 + 1)" })
            }
        }
        .onChange(of: draft.proposal) { session.reviewBusDraft() }
    }

    private var label: some View {
        Section("Name and colour") {
            TextField("Line name", text: $draft.name)
                .onChange(of: draft.name) { _, text in draft.name = String(text.prefix(BusDraft.nameLimit)) }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 8)], spacing: 8) {
                ForEach(busNames.indices, id: \.self) { i in
                    Button { draft.colour = i } label: {
                        Circle().fill(Color(paint(busColours[i]))).frame(width: 36, height: 36)
                            .overlay {
                                if i == draft.colour { Image(systemName: "checkmark").bold().foregroundStyle(.white) }
                            }
                            .frame(width: 44, height: 44).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).accessibilityLabel(busNames[i])
                    .accessibilityAddTraits(i == draft.colour ? .isSelected : [])
                }
            }
            .accessibilityElement(children: .contain).accessibilityLabel("Line colour")
        }
    }

    private var route: some View {
        Section {
            if let issue = state.plan?.problem { Text(issue).foregroundStyle(.red) }
            if draft.stops.count < 2 { Text("Choose at least two stops. Buses return along the same route.") }
            ForEach(draft.stops.indices, id: \.self) { stop($0) }
            if let quote = state.quote, !quote.reach.isEmpty {
                VStack(alignment: .leading, spacing: 3) {
                    Text(quote.reach).bold() + Text(quote.transfer.isEmpty ? "" : " · " + quote.transfer)
                    Text(quote.coverage).foregroundStyle(
                        quote.coverageChange == .loss ? .red
                            : quote.coverageChange == .gain ? Color(paint(busColours[5])) : ink)
                }
                .accessibilityElement(children: .combine)
            }
            Button("Continue on map") { session.transit.page = nil }
        } header: {
            Text("Stops · \(draft.stops.count)" + (state.plan.map { " · \(Int($0.reach)) m walk" } ?? ""))
        }
    }

    private func stop(_ i: Int) -> some View {
        HStack {
            Text("\(i + 1)").font(.caption.bold()).foregroundStyle(.white).frame(minWidth: 26, minHeight: 26)
                .background(Color(paint(busColours[draft.colour])), in: Circle())
            VStack(alignment: .leading, spacing: 3) {
                Text(state.stop(draft.stops[i])?.name ?? "New stop")
                if let places = state.quote?.stops, places.indices.contains(i) {
                    Text(places[i]).font(.subheadline)
                }
            }
            .accessibilityElement(children: .combine)
            Spacer()
            Menu {
                Button("Insert before") { insert(i) }
                Button("Insert after") { insert(i + 1) }
                Button("Remove from route", role: .destructive) { draft.remove(i) }
            } label: { Image(systemName: "ellipsis.circle").frame(width: 44, height: 44) }
            .accessibilityLabel("Edit stop \(i + 1)")
        }
    }

    private func insert(_ index: Int) {
        draft.insertAt = index
        session.transit.page = nil
    }

    private var service: some View {
        Section(scheduling ? "Periods" : "Service") {
            Picker("Periods", selection: Binding(get: { draft.periods.count }, set: divide)) {
                Text("All day").tag(0)
                ForEach(3...5, id: \.self) { Text("\($0) periods").tag($0) }
            }
            VStack(alignment: .leading, spacing: 6) {
                Text("Set by").accessibilityHidden(true)
                Picker("Set by", selection: $byGap) {
                    Text("Buses").tag(false)
                    Text("Gap").tag(true)
                }
                .pickerStyle(.segmented)
            }
            if let schedule = state.schedule, let quote = state.quote {
                ForEach(draft.hours.indices, id: \.self) { i in
                    if schedule.periods.indices.contains(i), quote.periods.indices.contains(i) {
                        period(i, schedule.periods[i], quote.periods[i])
                    }
                }
            }
            Picker("Minimum gap at stop 1", selection: $draft.interval) {
                ForEach([5, 10, 20, 40] as [UInt32], id: \.self) { gap in
                    Text(busDuration(Double(gap))).tag(gap)
                }
            }
            if let quote = state.quote {
                if !quote.noService.isEmpty { Text(quote.noService).foregroundStyle(.red) }
                let words = [quote.schedule, quote.service, quote.wait, quote.advice, quote.breakEven, quote.fare]
                ForEach(words.filter { !$0.isEmpty }, id: \.self) { Text($0).font(.footnote) }
            }
        }
    }

    private func divide(_ count: Int) {
        guard count != draft.periods.count else { return }
        let starts = [3: [6, 16, 20], 4: [6, 10, 16, 20], 5: [6, 10, 16, 20, 23]]
        let old = draft.periods
        draft.fleet = max(1, draft.peak)
        draft.periods = (starts[count] ?? []).map { hour in
            let previous = old.last(where: { $0[0] <= hour }) ?? old.last
            return [hour, previous?[1] ?? draft.fleet]
        }
    }

    private func period(_ i: Int, _ steps: BusPeriodSteps, _ notes: PeriodNotes) -> some View {
        let count = draft.hours[i][1]
        let buses = "\(count) \(count == 1 ? "bus" : "buses")"
        let now = state.schedule?.hours[session.hour].period
        let up = byGap ? steps.longer : steps.more
        let down = byGap ? steps.more : steps.fewer
        func set(_ count: UInt32?) -> (() -> Void)? {
            count.map { count in { draft.setBuses(count, in: i) } }
        }
        return VStack(alignment: .leading, spacing: 4) {
            if !draft.periods.isEmpty {
                let first = i == 0 ? 0 : draft.periods[i - 1][0] + 1
                let last = i + 1 == draft.periods.count ? 23 : draft.periods[i + 1][0] - 1
                Picker("\(steps.label) from", selection: $draft.periods[i][0]) {
                    ForEach(first...last, id: \.self) { Text(String(format: "%02d:00", $0)).tag($0) }
                }
                if now == UInt32(i) { Text("Running now").font(.footnote.bold()) }
            }
            Stepper(onIncrement: set(up), onDecrement: set(down)) {
                VStack(alignment: .leading) {
                    Text(byGap ? notes.every : buses).bold()
                    Text((byGap ? buses : notes.every) + (notes.atLimit ? " · At limit" : ""))
                        .font(.subheadline).foregroundStyle(notes.atLimit ? Color(paint(busColours[2])) : ink)
                }
            }
            .accessibilityLabel("\(steps.label) \(byGap ? "gap" : "buses")")
            .accessibilityValue("\(buses), \(notes.every)\(notes.atLimit ? ", at limit" : "")")
        }
    }
}

struct BusSave: View {
    @ObservedObject var session: Session
    let draft: BusDraft

    var body: some View {
        let state = session.transit
        let line = state.line(draft.id)
        let ready = state.quote?.canSave == true
        VStack(spacing: 6) {
            Divider()
            if let line, line.stops != draft.stops {
                Text("Changing stops interrupts current journeys.").font(.footnote)
            }
            ViewThatFits(in: .horizontal) {
                HStack { price; Spacer(); save(ready) }
                VStack(alignment: .leading) { price; save(ready) }
            }
            .padding(.horizontal).padding(.bottom, 6)
        }
        .background(paper)
    }

    @ViewBuilder private var price: some View {
        let fleet = session.transit.fleetNote
        if let quote = session.transit.quote {
            VStack(alignment: .leading, spacing: 3) {
                Text(quote.peak).bold()
                if !fleet.isEmpty { Text(fleet) }
                if !quote.payment.isEmpty { Text(quote.payment).foregroundStyle(quote.short ? .red : ink) }
            }
            .font(.caption).fixedSize(horizontal: false, vertical: true)
            .accessibilityElement(children: .combine)
        }
    }

    private func save(_ ready: Bool) -> some View {
        Button { session.buses(.save) } label: {
            Text(draft.id == 0 ? "Start line" : session.transit.page == .schedule ? "Save schedule" : "Save changes")
                .bold().multilineTextAlignment(.center)
                .padding(.horizontal, 24).padding(.vertical, 4).frame(minHeight: 44).background(sun, in: Capsule())
        }
        .buttonStyle(.plain).disabled(!ready).opacity(ready ? 1 : 0.45)
    }
}
