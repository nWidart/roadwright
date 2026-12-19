import SwiftUI

struct SignalControls: View {
    let junction: JunctionView
    let edit: (JunctionEdit) -> Void
    @State private var selected = 0

    var body: some View {
        Toggle(
            isOn: Binding(
                get: { junction.lit },
                set: { on in
                    selected = 0
                    edit(.lights(on: on))
                })
        ) {
            Text("Traffic lights")
        }.frame(minHeight: 44).disabled(!junction.canLight)

        if !junction.canLight {
            Text(junction.motorway ? "Use the street end of the ramp." : "Lights need at least three roads.")
        } else if !junction.lit {
            JunctionDiagram(junction: junction, selected: nil, phase: nil, showsSigns: true) { _ in }
                .allowsHitTesting(false).accessibilityHidden(true).frame(height: 190)
            Text("Turn on lights for automatic phases. Adjust each green or choose the lanes yourself.")
                .font(.subheadline).multilineTextAlignment(.center)
        } else {
            HStack {
                Text("Cycle · \(junction.cycle) s")
                Spacer()
                Button {
                    selected = junction.phases.count
                    edit(.addPhase)
                } label: {
                    Label("Add phase", systemImage: "plus").frame(minHeight: 44)
                }
            }
            if !junction.phases.isEmpty {
                let index = min(selected, junction.phases.count - 1)
                let phase = junction.phases[index]
                let number = UInt32(index)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 66))]) {
                    ForEach(junction.phases.indices, id: \.self) { i in
                        Button {
                            selected = i
                        } label: {
                            VStack(spacing: 2) {
                                Text("Phase \(i + 1)").font(.caption.bold())
                                Text("\(junction.phases[i].seconds) s").font(.caption)
                            }.frame(maxWidth: .infinity, minHeight: 48)
                                .background(
                                    index == i ? sun : ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12)
                                )
                        }.accessibilityAddTraits(index == i ? .isSelected : [])
                    }
                }
                JunctionDiagram(junction: junction, selected: nil, phase: phase, showsSigns: false) {
                    edit(.toggle(phase: number, entry: $0.id))
                }.frame(height: 174)
                Text(phase.name).fixedSize(horizontal: false, vertical: true)
                Text(phase.turnSummary).font(.footnote)
                if phase.turns.contains(0) {
                    Text("U-turns give way. Each lane can use only its connected exits.").font(.caption)
                }
                HStack {
                    Button {
                        edit(.green(phase: number, seconds: max(4, phase.seconds - 2)))
                    } label: {
                        Image(systemName: "minus").frame(width: 44, height: 44)
                    }.accessibilityLabel("Shorter phase").disabled(phase.seconds <= 4)
                    Text("\(phase.seconds) s").monospacedDigit()
                    Button {
                        edit(.green(phase: number, seconds: phase.seconds + 2))
                    } label: {
                        Image(systemName: "plus").frame(width: 44, height: 44)
                    }.accessibilityLabel("Longer phase").disabled(phase.seconds >= 60)
                }
                if phase.clash {
                    Label("Crossing traffic shares this green.", systemImage: "exclamationmark.triangle.fill")
                        .foregroundStyle(.red)
                }
                Text("Tap a lane to change its light. Directions show where traffic comes from. Lane 1 is by the right kerb.").font(.caption)
                if phase.movements.contains(where: { !$0.protected }) {
                    Text("Dashed green turns give way.").font(.caption)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 104))]) {
                    ForEach(junction.entries, id: \.id) { lane in
                        let on = phase.serves(lane.id)
                        Button {
                            edit(.toggle(phase: number, entry: lane.id))
                        } label: {
                            HStack {
                                Circle().fill(on ? Color.green : .red).frame(width: 11, height: 11)
                                Text(lane.label)
                            }.font(.caption.bold()).frame(maxWidth: .infinity, minHeight: 44)
                                .background(ink.opacity(0.05), in: Capsule())
                        }.accessibilityValue(on ? "Green" : "Red")
                    }
                }
                if !phase.movements.isEmpty {
                    VStack(spacing: 3) {
                        Text("\(phase.waiting) waiting · Peak \(phase.peak.map(String.init) ?? "—")")
                        Text(phase.usedPercent.map { "\($0)% of green used" } ?? "No green measured yet")
                        Text("Recent traffic · Up to 120 seconds").foregroundStyle(ink.opacity(0.65))
                    }.font(.caption)
                }
                HStack {
                    Button {
                        selected = index - 1
                        edit(.move(phase: number, earlier: true))
                    } label: {
                        Image(systemName: "arrow.left").frame(width: 44, height: 44)
                    }
                    .disabled(index == 0).accessibilityLabel("Move phase earlier")
                    Button {
                        selected = index + 1
                        edit(.move(phase: number, earlier: false))
                    } label: {
                        Image(systemName: "arrow.right").frame(width: 44, height: 44)
                    }
                    .disabled(index + 1 == junction.phases.count).accessibilityLabel("Move phase later")
                    Spacer()
                    Button("Delete phase") {
                        selected = max(0, index - 1)
                        edit(.remove(phase: number))
                    }.disabled(junction.phases.count == 1)
                }
            }
            if junction.manual {
                Button("Restore automatic phases") {
                    selected = 0
                    edit(.automatic)
                }.frame(minHeight: 44)
            }
        }
    }
}
