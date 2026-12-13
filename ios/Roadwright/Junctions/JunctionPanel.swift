import SwiftUI

struct JunctionPanel: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss
    @State private var tab = Tab.signs
    @State private var picked: UInt32?
    @State private var confirmReset = false

    enum Tab: String, CaseIterable {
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
                    Button {
                        session.undo()
                    } label: {
                        Label("Undo", systemImage: "arrow.uturn.backward")
                    }.disabled(!session.canUndo || session.junction.busy)
                    Button("Done") { dismiss() }
                        .padding(.horizontal, 16).frame(minHeight: 44).background(sun, in: Capsule())
                }
                HStack(spacing: 3) {
                    ForEach(Tab.allCases, id: \.self) { item in
                        Button {
                            tab = item
                            session.junction.message = nil
                        } label: {
                            Text(item.rawValue).frame(maxWidth: .infinity, minHeight: 44)
                                .background(item == tab ? sun : .clear, in: RoundedRectangle(cornerRadius: 12))
                                .contentShape(Rectangle())
                        }
                        .accessibilityAddTraits(item == tab ? .isSelected : [])
                    }
                }
                .padding(3).background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 15))
                ScrollView {
                    VStack(spacing: 12) {
                        if tab == .lights {
                            SignalControls(junction: junction, edit: session.changeJunction)
                        } else {
                            approaches(junction)
                        }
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
            .foregroundStyle(ink).tint(ink).font(.subheadline.bold()).buttonStyle(.plain)
            .presentationDetents([.height(585), .large])
            .presentationDragIndicator(.visible).presentationBackground(paper).presentationCornerRadius(28)
            .alert("Reset this junction?", isPresented: $confirmReset) {
                Button("Reset", role: .destructive) { session.changeJunction(.reset) }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("Restore automatic lanes and remove local lights and signs. Priority roads stay marked.")
            }
            .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
        }
    }

    @ViewBuilder
    private func approaches(_ j: JunctionView) -> some View {
        let options = tab == .signs ? j.approaches : j.entries
        let chosen = options.first { $0.id == picked } ?? options.first
        if let chosen {
            JunctionDiagram(junction: j, selected: chosen, phase: nil, showsSigns: tab == .signs) {
                picked = $0.id
                session.junction.message = nil
            }.frame(height: 182)
            Text(
                tab == .signs ? "Traffic from the \(chosen.direction.lowercased())" : "Choose an incoming lane")
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 72), spacing: 5)], spacing: 5) {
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
                                Text(["None", "Yield", "Stop"][index])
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
        ForEach(exits.indices, id: \.self) { i in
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
                    Text(exit.label)
                    Image(systemName: active ? "checkmark.circle.fill" : "circle").font(.title3)
                }.padding(.horizontal, 12).frame(minHeight: 46)
                    .background(
                        active ? sun.opacity(0.45) : ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
            }.accessibilityValue(active ? "Allowed" : "Off")
        }
    }
}
