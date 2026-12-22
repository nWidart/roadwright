import SwiftUI

struct BusManager: View {
    @ObservedObject var session: Session
    // The day of the report stays when the player looks at another line.
    @State private var day: UInt32?
    // Very large words would leave no room above a fixed bar.
    @Environment(\.dynamicTypeSize) private var typeSize
    private var state: Transit { session.transit }

    private var title: String {
        switch state.page {
        case .line(let id): state.line(id)?.name ?? "Line"
        case .report: "Bus performance"
        case .stop(let id): state.stop(id)?.name ?? "Stop"
        case .service: state.draft?.id == 0 ? "New bus line" : "Edit line"
        case .schedule: "Service schedule"
        case .manager, nil: "Buses"
        }
    }

    var body: some View {
        NavigationStack {
            content
                .id(state.page)
                .scrollContentBackground(.hidden).background(paper)
                .navigationTitle(title).navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    if state.page != .manager {
                        ToolbarItem(placement: .topBarLeading) { Button("Back", action: session.leaveBusPage) }
                    }
                    if state.draft == nil {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Close") { session.transit.page = nil }
                        }
                    }
                }
                .safeAreaInset(edge: .bottom) {
                    VStack(spacing: 0) {
                        if !typeSize.isAccessibilitySize, state.page == .service || state.page == .schedule, let draft = state.draft {
                            BusSave(session: session, draft: draft)
                        }
                        if let issue = state.problem {
                            Text(issue).font(.callout.bold()).foregroundStyle(.red)
                                .padding().frame(maxWidth: .infinity).background(paper)
                        }
                    }
                }
        }
        .modifier(LeaveSchedule(session: session, page: true))
        .modifier(AskAboutBuses(session: session))
        .tint(ink).disabled(state.busy).interactiveDismissDisabled(state.busy)
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible)
    }

    @ViewBuilder private var content: some View {
        if case .report(let id) = state.page {
            ScrollView {
                if let line = state.line(id), let report = state.report {
                    BusPerformance(session: session, line: line, report: report, day: $day)
                }
            }
        } else {
            List {
                switch state.page {
                case .line(let id):
                    if let line = state.line(id), let notes = state.notes[id] {
                        BusLineView(session: session, line: line, notes: notes)
                    }
                case .stop(let id):
                    if let stop = state.stop(id), let board = state.board {
                        BusStopPage(session: session, stop: stop, board: board)
                    }
                case .service, .schedule:
                    if let draft = state.draft {
                        BusService(session: session, scheduling: state.page == .schedule, draft: Binding(
                            get: { session.transit.draft ?? draft },
                            set: { session.transit.draft = $0 }))
                        if typeSize.isAccessibilitySize { Section { BusSave(session: session, draft: draft) } }
                    }
                default: BusList(session: session)
                }
            }
        }
    }
}

// Asks before the changes to a schedule go: on its page after Back, or on the
// map after a swipe took the page away.
struct LeaveSchedule: ViewModifier {
    @ObservedObject var session: Session
    let page: Bool

    func body(content: Content) -> some View {
        let asks = session.transit.leaving && (session.transit.page != nil) == page
        content.alert("Discard schedule changes?", isPresented: Binding(get: { asks }, set: { _ in })) {
            Button("Discard changes", role: .destructive) { session.leaveSchedule() }
            Button("Keep editing", role: .cancel) { session.keepSchedule() }
        }
    }
}

// The question belongs to the sheet. A row that asked can scroll away, and it
// would take its question along.
private struct AskAboutBuses: ViewModifier {
    @ObservedObject var session: Session

    func body(content: Content) -> some View {
        let question = session.transit.question
        content.alert(question?.words ?? "", isPresented: Binding(get: { question != nil }, set: { _ in }), presenting: question) {
            Button($0.confirm, role: $0.destructive ? .destructive : nil) { session.answerBusQuestion() }
            Button("Cancel", role: .cancel) { session.transit.question = nil }
        }
    }
}

extension View {
    // A menu in a list only takes taps on its words, unlike a button.
    func busRow() -> some View {
        frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).contentShape(Rectangle())
    }

    // A number in white on a colour.
    func busBadge(_ colour: Color, in shape: some Shape) -> some View {
        font(.caption.bold()).foregroundStyle(.white).frame(minWidth: 26, minHeight: 26).background(colour, in: shape)
    }
}

// The number of a line in its colour, as on the web.
struct LineBadge: View {
    private let line: BusLine

    init(_ line: BusLine) { self.line = line }

    var body: some View {
        Text("\(line.id)").padding(.horizontal, 6)
            .busBadge(Color(line.color), in: RoundedRectangle(cornerRadius: 8))
            .accessibilityHidden(true)
    }
}

// The main button of a list, as wide as its row.
struct BusAction: View {
    let title: String
    let symbol: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Label(title, systemImage: symbol).bold().multilineTextAlignment(.center).padding(.horizontal, 12)
                .frame(maxWidth: .infinity, minHeight: 44).background(sun, in: Capsule())
        }.buttonStyle(.plain)
    }
}

private struct BusList: View {
    @ObservedObject var session: Session
    @SceneStorage("busSort") private var sort = BusSort.number
    @SceneStorage("busSortReversed") private var reversed = false
    private var state: Transit { session.transit }

    var body: some View {
        Section {
            BusAction(title: "New line", symbol: "plus") { session.startLine() }
            Button {
                session.transit.placing = true
                session.transit.page = nil
            } label: { Label("Place a stop", systemImage: "mappin.and.ellipse") }
        } footer: {
            if state.lines.isEmpty { Text("Tap streets in order to draw a line. Stops can be shared across lines.") }
        }
        if let f = state.budget {
            Section {
                if state.lines.count > 1 { sorting }
                ForEach(sort.order(state.lines, reversed: reversed)) { line in
                    Button { session.buses(.inspect(.line(line.id))) } label: { row(line) }
                }
                if !f.free { LabeledContent("Cash", value: dollars(f.cash, signed: false)) }
            } header: {
                Text("Fleet · \(f.running) in service · \(f.available) available")
            }
        }
        if !state.stops.isEmpty {
            Section("Bus stops · \(state.stops.count)") {
                ForEach(state.stops) { stop in
                    Button { session.buses(.inspect(.stop(stop.id))) } label: { row(stop) }
                }
            }
        }
    }

    // Choose the same column again to turn the order round, like the web.
    private var sorting: some View {
        Menu {
            ForEach(BusSort.allCases, id: \.self) { column in
                Button {
                    reversed = column == sort && !reversed
                    sort = column
                } label: {
                    if column == sort {
                        Label(column.rawValue, systemImage: arrow)
                    } else {
                        Text(column.rawValue)
                    }
                }
                .accessibilityAddTraits(column == sort ? .isSelected : [])
            }
        } label: {
            Label("Sort by \(sort.rawValue.lowercased())", systemImage: arrow)
                .busRow()
        }
        .accessibilityValue(sort.descends != reversed ? "Largest first" : "Smallest first")
        .accessibilityHint("Choose the same order again to reverse it")
    }

    private var arrow: String { sort.descends != reversed ? "arrow.down" : "arrow.up" }

    private func row(_ line: BusLine) -> some View {
        let notes = state.notes[line.id]
        return HStack(alignment: .top, spacing: 12) {
            LineBadge(line)
            VStack(alignment: .leading, spacing: 3) {
                Text(line.name).font(.headline)
                // The words of the service come a moment after the list.
                Text(notes?.status ?? "\(line.stops.count) stops")
                Text("\(busCount(line.fleet)) · \(line.aboard) on board · \(line.queue) waiting")
                if let notes, !notes.money.isEmpty { Text(notes.money) }
            }
            .font(.subheadline).multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.caption.bold()).padding(.top, 5).accessibilityHidden(true)
        }
        .frame(minHeight: 44).accessibilityElement(children: .combine)
    }

    private func row(_ stop: BusStop) -> some View {
        let notes = state.stopNotes[stop.id]
        let lines = (notes?.lines ?? []).compactMap(state.line)
        return HStack(spacing: 6) {
            VStack(alignment: .leading, spacing: 3) {
                Text(stop.name).font(.headline)
                if let notes { Text(notes.status).font(.subheadline) }
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            ForEach(lines.prefix(4)) { LineBadge($0) }
            if lines.count > 4 { Text("+\(lines.count - 4)").font(.caption.bold()).accessibilityHidden(true) }
        }
        .frame(minHeight: 44).accessibilityElement(children: .combine)
        .accessibilityHint(lines.map(\.name).joined(separator: ", "))
    }
}
