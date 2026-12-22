import SwiftUI

struct JunctionPanel: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss
    @State private var tab = Tab.signs
    @State private var picked: UInt32?
    @State private var confirmReset = false
    // Room for the name of a lane at every text size.
    @ScaledMetric(relativeTo: .caption) private var laneWidth: CGFloat = 88

    enum Tab: String, CaseIterable {
        case layouts = "Layouts"
        case signs = "Signs"
        case lights = "Lights"
        case lanes = "Lanes"
    }

    var body: some View {
        if let junction = session.junction.panel {
            VStack(spacing: 10) {
                HStack {
                    Text("Junction").font(.title2.bold())
                    Spacer()
                    HistoryButtons(session: session)
                    Button("Done") { dismiss() }
                        .padding(.horizontal, 16).frame(minHeight: 44).background(sun, in: Capsule())
                }
                // The four names share one row, like the tools on the map.
                .lineLimit(1).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                HStack(spacing: 3) {
                    ForEach(Tab.allCases, id: \.self) { item in
                        Button {
                            tab = item
                            session.junction.message = nil
                        } label: {
                            Text(item.rawValue).lineLimit(1).minimumScaleFactor(0.7).frame(maxWidth: .infinity, minHeight: 44)
                                .background(item == tab ? sun : .clear, in: RoundedRectangle(cornerRadius: 12))
                                .contentShape(Rectangle())
                        }
                        .accessibilityAddTraits(item == tab ? .isSelected : [])
                    }
                }
                .padding(3).background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 15))
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                ScrollView {
                    VStack(spacing: 12) {
                        if tab == .layouts {
                            layouts(junction)
                        } else if tab == .lights {
                            SignalControls(session: session, junction: junction, edit: session.changeJunction)
                        } else {
                            approaches(junction)
                        }
                        Text(junction.trafficSummary).font(.footnote).multilineTextAlignment(.center)
                            .fixedSize(horizontal: false, vertical: true)
                        Divider()
                        Button("Reset junction") { confirmReset = true }
                            .frame(minHeight: 44).disabled(junction.standard)
                    }.padding(2)
                }
                .scrollBounceBehavior(.basedOnSize)
                .allowsHitTesting(!session.junction.busy)
                .id(tab)
            }
            .padding(.horizontal, 16).padding(.top, 16)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { session.junction.sheet = $0 }
            .foregroundStyle(ink).tint(ink).font(.subheadline.bold()).buttonStyle(.plain)
            .presentationDetents([.height(640), .large])
            .presentationDragIndicator(.visible).presentationBackground(paper).presentationCornerRadius(28)
            .alert("Reset this junction?", isPresented: $confirmReset) {
                Button("Reset", role: .destructive) { session.changeJunction(.reset) }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("Restore automatic lanes and remove local lights and signs. Priority roads stay marked.")
            }
            .onAppear { if session.junction.lanesFirst { tab = .lanes } }
            .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
        }
    }

    @ViewBuilder
    private func layouts(_ j: JunctionView) -> some View {
        if j.ring != nil {
            if let slip = Session.roads.first(where: { $0.name == "Slip road" }) {
                let locked = slip.level > (session.status?.level ?? 1)
                Button {
                    session.previewSlips(slip)
                } label: {
                    Label("Roundabout slips", systemImage: "arrow.triangle.turn.up.right.diamond")
                        .frame(maxWidth: .infinity, minHeight: 52).catalogueCard(false)
                }.disabled(locked)
                Text(locked ? "Unlocks at level \(slip.level)." : "Preview right turns around a four-way ring.")
            }
        } else if j.motorway || Set(j.lanes.map(\.road)).count < 3 {
            Text("Select a street junction with at least three roads to add turns or a roundabout.")
        } else {
            if let turns = Session.layouts.first(where: { $0.turn == j.turnShape }) {
                let locked = turns.level > (session.status?.level ?? 1)
                Button {
                    session.previewJunction(turns)
                } label: {
                    Label("Add turn lanes", systemImage: "arrow.turn.up.left")
                        .frame(maxWidth: .infinity, minHeight: 52).catalogueCard(false)
                }.disabled(locked)
                if locked { Text("Unlocks at level \(turns.level).") }
            }
            Text("Convert to roundabout").font(.headline)
            LazyVGrid(columns: LayoutCards.columns(0, nil), spacing: 9) {
                LayoutCards(session: session, group: 0, atJunction: true)
            }
            Text("Check the preview before building. Replaced roads may lose custom signs and lane connections.")
                .font(.footnote).fixedSize(horizontal: false, vertical: true)
        }
    }

    @ViewBuilder
    private func approaches(_ j: JunctionView) -> some View {
        let options = tab == .signs ? j.approaches : j.entries
        let chosen = options.first { $0.id == picked } ?? options.first
        if tab == .lanes {
            Text(j.state).font(.footnote).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
        } else {
            // The words are about lanes, so they lead there.
            Button { tab = .lanes } label: {
                HStack(spacing: 6) {
                    Text(j.state).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").accessibilityHidden(true)
                }
                .font(.footnote).padding(.horizontal, 12).frame(minHeight: 44)
                .background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12)).contentShape(Rectangle())
            }.accessibilityHint("Shows the lanes")
        }
        if let chosen {
            JunctionDiagram(junction: j, selected: chosen, phase: nil, showsSigns: tab == .signs, link: tab == .signs ? nil : {
                session.changeJunction(.link(entry: chosen.id, exit: $0.id))
            }) {
                picked = $0.id
                session.junction.message = nil
            }.frame(height: 182)
            Text(
                tab == .signs ? "Traffic from the \(chosen.direction.lowercased())" : "Choose a lane by where traffic comes from. Lane 1 is beside the right kerb.")
            LazyVGrid(columns: [GridItem(.adaptive(minimum: laneWidth), spacing: 5)], spacing: 5) {
                ForEach(options, id: \.id) { lane in
                    Button {
                        picked = lane.id
                        session.junction.message = nil
                    } label: {
                        Text(tab == .signs ? lane.direction : lane.label)
                            .font(.caption.bold()).frame(maxWidth: .infinity, minHeight: 44)
                            .background(lane.id == chosen.id ? sun : ink.opacity(0.06), in: Capsule())
                    }.accessibilityAddTraits(lane.id == chosen.id ? .isSelected : [])
                }
            }
            if tab == .signs { signs(j, chosen) } else { links(j, chosen) }
        } else {
            Text("No traffic enters here.").padding()
        }
    }

    @ViewBuilder
    private func signs(_ j: JunctionView, _ lane: JunctionLane) -> some View {
        if j.motorway {
            Text("Joining traffic gives way to the motorway.")
        } else {
            if j.lit {
                Button {
                    tab = .lights
                } label: {
                    Label("Turn off lights to edit signs", systemImage: "chevron.right.circle")
                        .frame(maxWidth: .infinity, minHeight: 64)
                        .background(sun.opacity(0.35), in: RoundedRectangle(cornerRadius: 14))
                }
            } else {
                HStack(spacing: 8) {
                    ForEach(0..<3) { index in
                        let kind = UInt32(index)
                        Button {
                            if lane.sign != kind { session.changeJunction(.sign(road: lane.road, kind: kind)) }
                        } label: {
                            VStack(spacing: 4) {
                                SignIcon(kind: kind).frame(width: 29, height: 29)
                                Text(["None", "Yield", "Stop"][index]).lineLimit(1).minimumScaleFactor(0.5)
                            }
                            .frame(maxWidth: .infinity, minHeight: 76)
                            .catalogueCard(lane.sign == kind)
                        }
                    }
                }
            }
            Toggle(
                isOn: Binding(
                    get: { lane.priority },
                    set: {
                        session.changeJunction(.priority(road: lane.road, on: $0))
                    })
            ) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("Priority road")
                    Text(
                        j.lit
                            ? "Lights take precedence here."
                            : lane.sign > 0
                                ? "This sign overrides priority here." : "Applies along the whole road."
                    )
                    .font(.caption).foregroundStyle(ink.opacity(0.75))
                }
            }.frame(minHeight: 46).tint(ink)
        }
    }

    @ViewBuilder
    private func links(_ j: JunctionView, _ lane: JunctionLane) -> some View {
        let exits = j.exits
        if let message = session.junction.message {
            Text(message).foregroundStyle(.red).font(.caption.bold())
        }
        Text("Allowed exits from \(lane.label)").frame(maxWidth: .infinity, alignment: .leading)
        ForEach(lane.exitOrder, id: \.self) { i in
            let exit = exits[i]
            let active = lane.exits.contains(exit.id)
            let turn = Int(lane.turns[i])
            Button {
                session.changeJunction(.link(entry: lane.id, exit: exit.id))
            } label: {
                HStack {
                    Image(
                        systemName: [
                            "arrow.uturn.left", "arrow.turn.up.left", "arrow.up", "arrow.turn.up.right",
                        ][turn]
                    )
                    .frame(width: 26)
                    Text(["U-turn", "Left", "Straight", "Right"][turn])
                    Spacer()
                    Text("To \(exit.label)")
                    Image(systemName: active ? "checkmark.circle.fill" : "circle").font(.title3)
                }.padding(.horizontal, 12).frame(minHeight: 46)
                    .background(
                        active ? sun.opacity(0.45) : ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
            }.accessibilityValue(active ? "Allowed" : "Off")
        }
    }
}
