import SwiftUI

// What a building card shows under its title: how satisfied its people are,
// then its needs or its people, one tab at a time.
struct BuildingDetails: View {
    @ObservedObject var session: Session
    let detail: InspectionDetail
    let building: BuildingReport
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        if session.overlay?.layer.isDemand == true { BusReachCard(session: session, building: building) }
        if let notes = detail.frame.building {
            ScoreCard(notes: notes)
            (typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 0))) {
                tab("Needs", people: false)
                tab("\(building.residents ? "Residents" : "Workers") \(detail.people.count)", people: true)
            }
            .padding(2).background(ink.opacity(0.08), in: RoundedRectangle(cornerRadius: 10))
            if session.inspector.people {
                PeopleList(session: session, residents: building.residents, facts: notes.facts, rows: detail.people)
            } else {
                needs(notes)
            }
        }
    }

    private func tab(_ title: String, people: Bool) -> some View {
        let selected = session.inspector.people == people
        return Button { session.inspector.people = people } label: {
            Text(title).bold().padding(.horizontal, 4).frame(maxWidth: .infinity, minHeight: 44)
                .background(selected ? .white : .clear, in: RoundedRectangle(cornerRadius: 8))
                .contentShape(Rectangle())
        }.accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder private func needs(_ notes: BuildingNotes) -> some View {
        if let supplied = building.supplied {
            words(notes.products).bold()
            ForEach(building.takes, id: \.self) { product in
                let here = supplied.contains(product)
                Label(product, systemImage: here ? "checkmark.circle" : "clock")
                    .accessibilityLabel("\(product), \(here ? "supplied" : "waiting")")
            }
        } else if !building.takes.isEmpty {
            words("Takes " + building.takes.joined(separator: " or ").lowercased())
        }
        if let makes = building.makes { words("Makes " + makes.lowercased()) }
        if !notes.capacity.isEmpty {
            VStack(alignment: .leading, spacing: 3) {
                ForEach(notes.capacity.indices, id: \.self) { i in
                    words(notes.capacity[i]).fontWeight(i == 0 ? .bold : .regular)
                }
            }
        }
        if let stock = building.stock { words(stock) }
        if !notes.emissions.isEmpty { words(notes.emissions) }
        ForEach(building.needs.indices, id: \.self) { i in
            let need = building.needs[i]
            Divider()
            HStack {
                words(need.title).bold()
                Spacer()
                switch need.state {
                case "pending": Text("Pending")
                case "met": Text("Met")
                default: Text("−\(Int((need.cost * 100).rounded())) pts")
                }
            }
            words(need.why)
            if let fix = need.fix { words(fix).fontWeight(.medium) }
            if let point = need.focus {
                Button {
                    session.focusInspection(point)
                    session.inspector.expanded = false
                } label: {
                    Label("Show on map", systemImage: "scope").bold().frame(minHeight: 44).contentShape(Rectangle())
                }
            }
        }
    }

    private func words(_ text: String) -> some View { Text(text).fixedSize(horizontal: false, vertical: true) }
}

// The papers of a score, a drive and a mark, as in the web panel.
enum CardPaper {
    static let good = Color(uiColor: paint(0xdef1e4))
    static let fair = Color(uiColor: paint(0xfff1c4))
    static let bad = Color(uiColor: paint(0xffe1dc))
    static let pending = Color(uiColor: paint(0xf0eee4))
    static let badInk = Color(uiColor: paint(0x8f1d12))
}

private extension BuildingMood {
    var paper: Color {
        switch self {
        case .pending: CardPaper.pending
        case .good: CardPaper.good
        case .fair: CardPaper.fair
        case .bad: CardPaper.bad
        }
    }

    var colour: Color {
        switch self {
        case .pending: Color(uiColor: paint(0x747c90))
        case .good: Color(uiColor: paint(0x22653e))
        case .fair: Color(uiColor: paint(0xf6c12c))
        case .bad: Color(uiColor: paint(0xf2695c))
        }
    }
}

// The score of a building out of 100, what it means and what takes the most
// from it.
private struct ScoreCard: View {
    let notes: BuildingNotes
    @ScaledMetric(relativeTo: .footnote) private var scaled: CGFloat = 54
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        // The largest text sizes leave no room beside the ring.
        let line = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(HStackLayout(spacing: 12))
        line {
            ZStack {
                Circle().fill(paper)
                Circle().inset(by: 3.5).stroke(ink.opacity(0.15), lineWidth: 7)
                Circle().inset(by: 3.5).trim(from: 0, to: CGFloat(notes.score) / 100)
                    .stroke(notes.mood.colour, lineWidth: 7).rotationEffect(.degrees(-90))
                Text("\(notes.score)").font(.subheadline.bold()).dynamicTypeSize(...DynamicTypeSize.accessibility2)
            }
            .frame(width: min(scaled, 100), height: min(scaled, 100))
            .accessibilityElement(children: .ignore).accessibilityLabel("\(notes.score) of 100")
            VStack(alignment: .leading, spacing: 2) {
                Text(notes.scoreLabel).bold()
                Text(notes.verdict).font(.subheadline.bold())
                Text(notes.reason)
            }.fixedSize(horizontal: false, vertical: true)
        }
        .padding(10).frame(maxWidth: .infinity, alignment: .leading)
        .background(notes.mood.paper, in: RoundedRectangle(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).stroke(ink.opacity(0.3)) }
        .accessibilityElement(children: .combine)
    }
}

// How the people here can commute by bus and how they commute now, while the
// map shows bus demand. It reads again with each reading of the layer.
private struct BusReachCard: View {
    @ObservedObject var session: Session
    let building: BuildingReport
    @State private var reach: BusReach?

    private struct Reading: Equatable {
        let building: String
        let survey: UInt64?
        let revision: UInt32?
    }

    var body: some View {
        Group {
            if let reach {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Estimated bus reach").bold()
                    Text(reach.access)
                    Text("Commuting now").bold()
                    Text(reach.commuting)
                }
                .fixedSize(horizontal: false, vertical: true)
                .padding(10).frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(uiColor: paint(0xe2f2eb)), in: RoundedRectangle(cornerRadius: 12))
                .accessibilityElement(children: .combine)
            } else {
                // Something has to be there to start the reading.
                Color.clear.frame(height: 0).accessibilityHidden(true)
            }
        }
        .task(id: Reading(building: building.id, survey: session.status.map { $0.tick / 10 },
                          revision: session.map?.snapshot.revision)) {
            reach = await session.busReach(of: building)
        }
    }
}
