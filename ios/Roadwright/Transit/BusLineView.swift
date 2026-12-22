import SwiftUI

struct BusLineView: View {
    private enum Question { case pause, resume, delete }

    @ObservedObject var session: Session
    let line: BusLine
    let notes: BusLineNotes
    @State private var question: Question?
    @State private var asking = false
    private var state: Transit { session.transit }

    var body: some View {
        Section {
            HStack(alignment: .top, spacing: 12) {
                LineBadge(line)
                Text(notes.status).font(.headline)
            }
            .accessibilityElement(children: .combine)
            ForEach([notes.problem, notes.unfunded].filter { !$0.isEmpty }, id: \.self) {
                Text($0).foregroundStyle(.red)
            }
            LabeledContent("On board", value: "\(line.aboard)")
            LabeledContent("Waiting", value: "\(line.queue)")
            LabeledContent("Completed", value: "\(line.completed)")
            Button("Show route") { session.showRoute(line) }
            if state.lines.count > 1 {
                Toggle("Show only this line", isOn: $session.transit.solo)
            }
        }
        Section("Fleet") {
            LabeledContent(notes.service) {
                Button { session.editLine(line, page: .schedule) } label: { Text("Schedule").frame(minHeight: 30) }
                    .buttonStyle(.bordered).disabled(!notes.problem.isEmpty)
            }
            LabeledContent("Town fleet", value: notes.townFleet)
            if !notes.money.isEmpty { LabeledContent("This line", value: notes.money) }
            if let move = state.move {
                Menu {
                    ForEach(move.targets, id: \.id) { target in
                        Button(target.name) { session.buses(.change(.transfer(from: line.id, to: target.id))) }
                    }
                } label: {
                    Text("Move \(move.bus) to…").busRow()
                }
                .disabled(!move.wait.isEmpty)
            }
            let tip = state.move?.wait ?? notes.tip
            if !tip.isEmpty { Text(tip).font(.footnote) }
            ForEach(Array(zip(line.buses.indices, notes.buses)), id: \.0) { i, position in
                let bus = line.buses[i]
                Button { session.showOnMap(bus.pos, zoom: 2) } label: {
                    LabeledContent {
                        Text("\(bus.load) / \(line.seats)")
                    } label: {
                        Text("Bus \(i + 1)")
                        Text(position)
                    }
                }
                .disabled(notes.offDuty[i])
                .accessibilityHint("Shows the bus on the map")
            }
        }
        Section {
            ForEach(line.stops.indices, id: \.self) { i in
                if let stop = state.stop(line.stops[i]) { row(stop, i) }
            }
        } header: {
            Text("Stops")
        } footer: {
            Text("Estimated time from stop 1. Buses return in reverse order.")
        }
        Section("Performance") {
            LabeledContent("Round trip", value: notes.roundTrip)
            LabeledContent("Direct reach", value: notes.directReach)
            LabeledContent("Reach with one change", value: notes.transferReach)
            LabeledContent("Seats occupied now", value: "\(line.aboard) / \(line.seats * line.buses.count)")
            LabeledContent("Total boardings", value: "\(line.boarded)")
            LabeledContent("Total who gave up waiting", value: "\(line.missed)")
            Button("Bus performance") { session.buses(.inspect(.report(line.id))) }
        }
        Section {
            BusAction(title: "Edit line", symbol: "pencil") { session.editLine(line, page: .service) }
            Button("Copy line") { session.editLine(line, copy: true, page: .service) }
            Button(line.paused ? "Resume line" : "Pause line") {
                if line.paused && notes.resumeQuestion.isEmpty {
                    session.buses(.change(.pause(id: line.id, paused: false)))
                } else {
                    ask(line.paused ? .resume : .pause)
                }
            }
            .disabled(line.paused && notes.short)
            Button("Delete line", role: .destructive) { ask(.delete) }
        } footer: {
            if !notes.resume.isEmpty { Text(notes.resume).foregroundStyle(notes.short ? .red : ink) }
        }
        .confirmationDialog(words.0, isPresented: $asking, titleVisibility: .visible) {
            Button(words.1, role: question == .resume ? nil : .destructive) {
                switch question {
                case .pause: session.buses(.change(.pause(id: line.id, paused: true)))
                case .resume: session.buses(.change(.pause(id: line.id, paused: false)))
                case .delete: session.buses(.change(.removeLine(id: line.id)))
                case nil: break
                }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func ask(_ next: Question) {
        question = next
        asking = true
    }

    private var words: (String, String) {
        switch question {
        case .resume: (notes.resumeQuestion, "Confirm purchase")
        case .delete: (notes.deleteQuestion, "Confirm deletion")
        case .pause, nil: (notes.pauseQuestion, "Confirm pause")
        }
    }

    @ViewBuilder private func row(_ stop: BusStop, _ i: Int) -> some View {
        let time = notes.times.indices.contains(i) ? notes.times[i] : ""
        Button { session.buses(.inspect(.stop(stop.id))) } label: {
            LabeledContent {
                Text("\(line.waiting[i]) waiting")
            } label: {
                Text("\(i + 1). \(stop.name)")
                if !time.isEmpty { Text(time) }
            }
        }
        ForEach((state.stopNotes[stop.id]?.lines ?? []).filter { $0 != line.id }, id: \.self) { id in
            if let other = state.line(id) {
                Button { session.buses(.inspect(.line(id))) } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "arrow.left.arrow.right").font(.caption.bold()).accessibilityLabel("Change to")
                        LineBadge(other)
                        Text(other.name + (other.paused ? " · Paused" : other.broken ? " · No route" : ""))
                            .font(.subheadline)
                    }
                    .padding(.leading, 16)
                }
            }
        }
    }
}
