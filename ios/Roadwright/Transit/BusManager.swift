import SwiftUI

struct BusManager: View {
    @ObservedObject var session: Session
    private var state: Transit { session.transit }

    private var title: String {
        switch state.page {
        case .line(let id): state.line(id)?.name ?? "Line"
        case .stop(let id): state.stops.first { $0.id == id }?.name ?? "Stop"
        case .service: "Review route"
        default: "Buses"
        }
    }

    var body: some View {
        NavigationStack {
            List {
                switch state.page {
                case .manager: manager
                case .line(let id):
                    if let line = state.line(id) {
                        LineDetails(session: session, line: line).id(id)
                    }
                case .stop(let id):
                    if let stop = state.stops.first(where: { $0.id == id }) {
                        StopDetails(session: session, stop: stop).id(id)
                    }
                case .service:
                    if let draft = state.draft {
                        BusService(session: session, draft: Binding(
                            get: { session.transit.draft ?? draft },
                            set: { session.transit.draft = $0 }))
                    }
                case nil: EmptyView()
                }
            }
            .id(state.page)
            .scrollContentBackground(.hidden).background(paper)
            .navigationTitle(title).navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if state.page != .manager && state.page != .service {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Back") { session.buses(.inspect(.manager)) }
                    }
                }
                if state.page == .service {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Back") { session.transit.page = nil }
                    }
                } else {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Close") { session.transit.page = nil }
                    }
                }
            }
            .safeAreaInset(edge: .bottom) {
                VStack(spacing: 0) {
                    if state.page == .service, let draft = state.draft, let budget = state.budget {
                        BusPurchase(session: session, draft: draft, budget: budget)
                    }
                    if let issue = state.problem {
                        Text(issue).font(.callout.bold()).foregroundStyle(.red)
                            .padding().frame(maxWidth: .infinity).background(paper)
                    }
                }
            }
        }
        .tint(ink).disabled(state.busy).interactiveDismissDisabled(state.busy)
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible)
    }

    @ViewBuilder private var manager: some View {
        Section {
            Button { session.startLine() } label: {
                Label("New line", systemImage: "plus").bold()
                    .frame(maxWidth: .infinity, minHeight: 44).background(sun, in: Capsule())
            }.buttonStyle(.plain)
            Button {
                session.transit.placing = true
                session.transit.page = nil
            } label: { Label("Place a stop", systemImage: "mappin.and.ellipse") }
        } footer: {
            if state.lines.isEmpty { Text("Tap streets in order to draw a line. Stops can be shared across lines.") }
        }
        if let f = state.budget {
            Section("Fleet · \(f.running) in service · \(f.available) available") {
                ForEach(state.lines) { line in
                    Button { session.buses(.inspect(.line(line.id))) } label: {
                        HStack {
                            Image(systemName: "bus.fill").foregroundStyle(Color(line.color))
                            VStack(alignment: .leading) {
                                Text(line.name).bold()
                                Text("\(line.status) · \(line.stops.count) stops").font(.caption)
                            }
                            Spacer()
                            Image(systemName: "chevron.right").font(.caption.bold())
                        }.frame(minHeight: 44)
                    }
                }
                if !f.free { LabeledContent("Cash", value: dollars(f.cash, signed: false)) }
            }
        }
        if !state.stops.isEmpty {
            Section("Stops") {
                ForEach(state.stops) { stop in
                    Button(stop.name) { session.buses(.inspect(.stop(stop.id))) }
                }
            }
        }
    }
}

private struct StopDetails: View {
    @ObservedObject var session: Session
    let stop: BusStop
    @State private var remove = false
    @State private var name = ""
    private var lines: [BusLine] { session.transit.lines.filter { $0.stops.contains(stop.pos) } }

    var body: some View {
        Section {
            if session.transit.arrivals.isEmpty { Text("No buses due") }
            ForEach(session.transit.arrivals.indices, id: \.self) { i in
                let visit = session.transit.arrivals[i]
                let line = session.transit.line(visit.line)
                VStack(alignment: .leading, spacing: 4) {
                    LabeledContent(visit.towards, value: visit.estimate).bold()
                    if let line, line.buses.indices.contains(visit.bus) {
                        Text("\(line.name) · \(line.buses[visit.bus].load)/\(line.seats) seats taken")
                    }
                    ForEach(visit.queue.indices, id: \.self) { j in
                        let destination = visit.queue[j]
                        Text("\(destination.count) waiting for \(destination.name)").font(.caption)
                    }
                }
            }
        } header: {
            HStack {
                Text("Arrivals · \(session.status?.clock ?? "")")
                Spacer()
                Button(session.playing ? "Pause" : "Play") { session.playing.toggle() }
            }
        }
        Section {
            Button("Show on map") {
                session.camera = Camera(x: stop.pos.x, y: stop.pos.y, zoom: max(1.5, session.camera?.zoom ?? 1))
                session.transit.page = nil
            }
            Button("Start line here") { session.startLine(from: stop) }
            ForEach(lines) { line in
                Button(line.name) { session.buses(.inspect(.line(line.id))) }
            }
            LabeledContent("Transfers", value: "\(stop.transfers)")
        }
        Section("Stop name") {
            TextField("Stop name", text: $name)
            Button("Rename") { session.buses(.change(.renameStop(id: stop.id, name: name))) }
                .disabled(name == stop.name)
            if lines.isEmpty {
                Button("Remove stop", role: .destructive) { remove = true }
                    .confirmationDialog("Remove this stop?", isPresented: $remove, titleVisibility: .visible) {
                        Button("Remove stop", role: .destructive) { session.buses(.change(.removeStop(id: stop.id))) }
                    }
            }
        }
        .onAppear { name = stop.name }
    }
}

private struct LineDetails: View {
    @ObservedObject var session: Session
    let line: BusLine
    @State private var name = ""
    @State private var tint = 0
    @State private var remove = false

    var body: some View {
        Section {
            LabeledContent(line.status, value: "\(line.buses.count) assigned")
            Button("Show route") {
                if let p = line.stops.first {
                    session.camera = Camera(x: p.x, y: p.y, zoom: max(1, session.camera?.zoom ?? 1))
                }
                session.transit.page = nil
            }
            Button("Edit stops") { session.startLine(line) }
            Button("Fleet and schedule") {
                session.startLine(line)
                session.transit.page = .service
            }
            if line.paused, let f = session.transit.budget, !f.free {
                let cost = max(0, line.buses.count - f.available) * f.price
                LabeledContent("Purchase on resume", value: dollars(cost, signed: false))
            }
            Button(line.paused ? "Resume service" : "Pause service") {
                session.buses(.change(.pause(id: line.id, paused: !line.paused)))
            }
        }
        Section("Stops") {
            ForEach(line.stops.indices, id: \.self) { i in
                if let stop = session.transit.stop(line.stops[i]) {
                    Button { session.buses(.inspect(.stop(stop.id))) } label: {
                        LabeledContent("\(i + 1). \(stop.name)", value: "\(line.waiting[i]) waiting")
                    }
                }
            }
        }
        Section("Fleet") {
            ForEach(line.buses.indices, id: \.self) { i in
                let vehicle = line.buses[i]
                Button {
                    session.camera = Camera(x: vehicle.pos.x, y: vehicle.pos.y, zoom: max(2, session.camera?.zoom ?? 1))
                    session.transit.page = nil
                } label: {
                    LabeledContent("Bus \(i + 1)", value: "\(vehicle.load)/\(line.seats) · Next stop \(vehicle.next + 1)")
                }
            }
            if !line.paused && line.buses.count > 1 {
                ForEach(session.transit.lines) { other in
                    if other.id != line.id && !other.paused && !other.broken && other.buses.count < 6 {
                        Button("Move one bus to \(other.name)") {
                            session.buses(.change(.transfer(from: line.id, to: other.id)))
                        }
                    }
                }
            }
        }
        BusPerformance(history: session.transit.history)
        Section("Line details") {
            TextField("Line name", text: $name)
            Picker("Colour", selection: $tint) {
                ForEach(busNames.indices, id: \.self) { i in
                    Label(busNames[i], systemImage: "circle.fill").tint(Color(paint(busColours[i]))).tag(i)
                }
            }
            Button("Save details") {
                session.buses(.change(.label(id: line.id, name: name, colour: UInt8(tint))))
            }.disabled(name == line.name && tint == line.tint)
            Button("Remove line", role: .destructive) { remove = true }
                .confirmationDialog("Remove this line and keep its stops?", isPresented: $remove, titleVisibility: .visible) {
                    Button("Remove line", role: .destructive) { session.buses(.change(.removeLine(id: line.id))) }
                }
        }
        .onAppear { name = line.name; tint = line.tint }
    }
}
