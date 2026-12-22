import SwiftUI

struct BusStopPage: View {
    @ObservedObject var session: Session
    let stop: BusStop
    let board: BusStopBoard
    @State private var remove = false
    @State private var name = ""
    private var lines: [BusLine] { session.transit.lines.filter { $0.stops.contains(stop.pos) } }

    var body: some View {
        Section {
            if !board.unassigned.isEmpty { Text(board.unassigned) }
            ForEach(board.arrivals.indices, id: \.self) { arrival(board.arrivals[$0]) }
            ForEach(board.idle.indices, id: \.self) { i in
                let idle = board.idle[i]
                HStack(spacing: 12) {
                    if let line = session.transit.line(idle.line) { LineBadge(line) }
                    LabeledContent(idle.name, value: idle.reason)
                }
                .accessibilityElement(children: .combine)
            }
        } header: {
            HStack {
                Text("Arrivals · \(session.status?.clock ?? "")")
                Spacer()
                Button { session.togglePlayback() } label: {
                    Text(session.playing ? "Pause" : "Play").padding(.horizontal, 12).frame(minWidth: 44, minHeight: 44)
                        .contentShape(Rectangle())
                }
            }
        }
        if !lines.isEmpty {
            Section {
                LabeledContent(board.waiting, value: board.transfers).bold()
                ForEach(board.arrivals.indices, id: \.self) { i in
                    let visit = board.arrivals[i]
                    ForEach(visit.queue.indices, id: \.self) { j in
                        let line = session.transit.line(visit.line)
                        HStack(spacing: 12) {
                            if let line { LineBadge(line) }
                            LabeledContent(visit.queue[j].to, value: "\(visit.queue[j].waiting)")
                        }
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("\(line?.name ?? "Bus"), \(visit.queue[j].to)")
                        .accessibilityValue("\(visit.queue[j].waiting) waiting")
                    }
                }
            }
        }
        Section {
            Button("Show on map") { session.showOnMap(stop.pos) }
            Button("Start line here") { session.startLine(from: stop) }
            ForEach(lines) { line in
                Button { session.buses(.inspect(.line(line.id))) } label: {
                    HStack(spacing: 12) { LineBadge(line); Text(line.name) }
                }
            }
        }
        Section {
            TextField("Stop name", text: $name)
                .onChange(of: name) { _, text in name = String(text.prefix(BusDraft.nameLimit)) }
            Button("Rename") { session.buses(.change(.renameStop(id: stop.id, name: name))) }
                .disabled(name == stop.name)
            Button("Remove stop", role: .destructive) { remove = true }
                .disabled(!lines.isEmpty)
                .confirmationDialog("Remove this stop?", isPresented: $remove, titleVisibility: .visible) {
                    Button("Remove stop", role: .destructive) { session.buses(.change(.removeStop(id: stop.id))) }
                }
        } header: {
            Text("Stop name")
        } footer: {
            Text(lines.isEmpty ? "Available for any line." : "Remove from all lines first.")
        }
        .onAppear { name = stop.name }
    }

    private func arrival(_ visit: BusArrivalNotes) -> some View {
        HStack(alignment: .top, spacing: 12) {
            if let line = session.transit.line(visit.line) { LineBadge(line) }
            VStack(alignment: .leading, spacing: 3) {
                LabeledContent {
                    Text((visit.starts ? "Starts " : "") + visit.time).foregroundStyle(ink)
                } label: {
                    Text(visit.towards)
                }.bold()
                Text("\(visit.bus) · \(visit.seats) on board").font(.subheadline)
            }
        }
        .accessibilityElement(children: .combine)
    }
}
