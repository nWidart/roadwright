import SwiftUI

struct SignalControls: View {
    @ObservedObject var session: Session
    let junction: JunctionView
    let edit: (JunctionEdit) -> Void
    @State private var selected = 0
    @ScaledMetric(relativeTo: .caption) private var phaseWidth: CGFloat = 78
    @ScaledMetric(relativeTo: .caption) private var laneWidth: CGFloat = 104

    private func live(_ phase: Int) -> PhaseNow? {
        session.junction.lights.flatMap { $0.phases.indices.contains(phase) ? $0.phases[phase] : nil }
    }

    var body: some View {
        controls
            .task(id: junction.lit) { if junction.lit { session.watchLights() } }
            .onDisappear { session.junction.lights = nil }
    }

    private var addPhase: some View {
        Button {
            selected = junction.phases.count
            edit(.addPhase)
        } label: {
            Label("Add phase", systemImage: "plus").frame(minHeight: 44)
        }
    }

    @ViewBuilder private var controls: some View {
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
            if let lights = session.junction.lights { SignalStatus(session: session, lights: lights) }
            ViewThatFits(in: .horizontal) {
                HStack {
                    Text("Cycle · \(junction.cycle) s").fixedSize()
                    Spacer()
                    addPhase.fixedSize()
                }
                VStack(alignment: .leading) {
                    Text("Cycle · \(junction.cycle) s")
                    addPhase
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if !junction.phases.isEmpty {
                let index = min(selected, junction.phases.count - 1)
                let phase = junction.phases[index]
                let number = UInt32(index)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: phaseWidth))]) {
                    ForEach(junction.phases.indices, id: \.self) { i in
                        Button {
                            selected = i
                        } label: {
                            VStack(spacing: 2) {
                                Text("Phase \(i + 1)").font(.caption.bold())
                                Text("\(junction.phases[i].seconds) s").font(.caption)
                                if let lights = session.junction.lights {
                                    // Every button keeps the room, so none jumps when its turn comes.
                                    let now = live(i)?.active == true
                                    Label("\(lights.left) s left", systemImage: lights.stage.symbol)
                                        .font(.caption2.bold()).labelStyle(.titleAndIcon)
                                        .opacity(now ? 1 : 0).accessibilityHidden(!now)
                                }
                            }.padding(.vertical, 4).frame(maxWidth: .infinity, minHeight: 48)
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
                LazyVGrid(columns: [GridItem(.adaptive(minimum: laneWidth))]) {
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
                if let now = live(index) { SignalFigures(now: now, sample: session.junction.lights?.sample ?? "") }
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

private extension SignalStage {
    var symbol: String {
        switch self {
        case .green: "arrow.up.circle.fill"
        case .amber: "exclamationmark.circle.fill"
        case .allRed: "minus.circle.fill"
        }
    }

    var colour: Color {
        switch self {
        case .green: Color(red: 0.07, green: 0.45, blue: 0.29)
        case .amber: Color(red: 0.60, green: 0.36, blue: 0.02)
        case .allRed: Color(red: 0.72, green: 0.16, blue: 0.14)
        }
    }
}

// The phase that has the lights, with the clock beside it. The town runs on
// behind the panel, and it has to run to be measured.
private struct SignalStatus: View {
    let session: Session
    let lights: LightsNow

    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
        layout {
            HStack(spacing: 8) {
                Image(systemName: lights.stage.symbol).font(.title3).foregroundStyle(lights.stage.colour)
                    .accessibilityHidden(true)
                Text(lights.current).fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            PlaybackControls(session: session)
        }
        .padding(.leading, 12).padding(.trailing, 6).padding(.vertical, 6)
        .background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
    }
}

// How well traffic uses the green of a phase, now and before a new timing.
private struct SignalFigures: View {
    let now: PhaseNow
    let sample: String

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(now.queue)
            Text(now.green)
            if let used = now.used {
                ProgressView(value: min(100, max(0, used)), total: 100)
                    .tint(SignalStage.green.colour).accessibilityHidden(true)
            }
            Text(now.share)
            if !now.before.isEmpty {
                Text(now.before).padding(8).frame(maxWidth: .infinity, alignment: .leading)
                    .background(sun.opacity(0.35), in: RoundedRectangle(cornerRadius: 10))
            }
            Text(sample).foregroundStyle(ink.opacity(0.75))
            DisclosureGroup {
                Text("Peak counts vehicles waiting below 1 m/s. Green use counts traffic crossing at 1 m/s or faster. Edits reset live readings.")
                    .frame(maxWidth: .infinity, alignment: .leading)
            } label: {
                Text("How to read the lights").bold().frame(minHeight: 44)
            }
        }
        .font(.caption).fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12).background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
    }
}
