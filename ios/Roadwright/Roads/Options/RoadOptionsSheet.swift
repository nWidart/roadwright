import SwiftUI

struct RoadHeightBar: View {
    @ObservedObject var session: Session

    var body: some View {
        VStack(spacing: 2) {
            ForEach([Int32(2), 1, 0], id: \.self) { level in
                let selected = session.options.level == level
                Button {
                    session.chooseRoadHeight(level)
                } label: {
                    Text(level == 0 ? "Ground" : "L\(level)")
                        .font(level == 0 ? .caption.bold() : .subheadline.bold())
                        .lineLimit(1).minimumScaleFactor(0.75)
                        .frame(width: 56, height: 44)
                        .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 13))
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(RoadOptions.name(level))
                .accessibilityAddTraits(selected ? .isSelected : [])
                .accessibilityHint(session.start == nil ? "Set the starting height" : "Set the next point's height")
            }
        }
        .buttonStyle(.plain)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .padding(4)
        .background(paper, in: RoundedRectangle(cornerRadius: 17))
        .compositingGroup()
        .shadow(color: ink.opacity(0.2), radius: 4, y: 2)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Road height")
    }
}

struct RoadOptionsButton: View {
    @ObservedObject var session: Session
    @State private var open = false

    var body: some View {
        let options = session.options
        Button {
            session.cancelTouch()
            Task {
                // Finish any queued release before changing its options.
                await session.waitForInput()
                open = session.bar == .street && session.roadMode == .draw
            }
        } label: {
            VStack(spacing: 1) {
                Image(systemName: "slider.horizontal.3").font(.subheadline.bold())
                if options.flipped {
                    Text("←")
                        .font(.caption2.bold()).lineLimit(1)
                }
            }
            .frame(width: 44, height: 44)
            .background(ink.opacity(0.07), in: Circle())
            .contentShape(Rectangle())
        }
        .accessibilityLabel("Road options")
        .accessibilityValue(options.flipped ? "Reversed" : "")
        .sheet(isPresented: $open) { RoadOptionsSheet(session: session) }
    }
}

private struct RoadOptionsSheet: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss
    @Environment(\.verticalSizeClass) private var size
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(spacing: 4) {
            HStack {
                Text("Road options").font(.headline)
                Spacer(minLength: 0)
                HistoryButtons(session: session)
                Button("Done") { dismiss() }
                    .font(.subheadline.bold()).padding(.horizontal, 12).frame(height: 44)
                    .background(sun, in: Capsule())
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    if !session.canElevate {
                        Label("Raised roads unlock at city level \(elevationLevel()).", systemImage: "lock.fill").font(.caption)
                    }
                    Toggle("Snapping", isOn: $session.options.assisted)
                    Picker("Curve from a road end", selection: $session.options.shortTurn) {
                        Text("Short turn").tag(true)
                        Text("Wide curve").tag(false)
                    }
                    .pickerStyle(.segmented)
                    .disabled(session.options.holding && session.options.assisted)
                    Toggle("Smooth turns on tap", isOn: $session.options.smoothTaps)
                        .disabled(session.options.shortTurn || (session.options.holding && session.options.assisted))
                    hint("Tap ahead to follow a road end. Turn off for straight lines.")
                    radius
                    if session.road.maxBusLanes > 0 {
                        Divider()
                        Text("Bus lanes")
                        Picker("Bus lanes", selection: $session.options.busLanes) {
                            Text("None").tag(UInt8(0))
                            Text("Forward").tag(UInt8(1))
                            if session.road.maxBusLanes == 2 { Text("Both ways").tag(UInt8(2)) }
                        }.pickerStyle(.segmented)
                    }
                    if session.singleOneWay {
                        Divider()
                        Toggle("Reverse traffic", isOn: $session.options.flipped)
                            .disabled(session.options.pinKind == .open)
                        hint(session.options.pinKind == .open ? "Start a new road to change direction."
                             : session.options.flipped ? "Traffic runs back towards the pin." : "Traffic follows your finger.")
                        Toggle("Add slip lane", isOn: $session.options.slipLane)
                        hint(session.options.slipLane ? "Add room to slow down or speed up where space allows."
                             : "Leave or join directly from the kerb lane.")
                    }
                }
                .font(.subheadline.weight(.medium))
                .padding(.vertical, 10)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .padding(.horizontal, 18).padding(.top, 16)
        .foregroundStyle(ink).tint(ink).buttonStyle(.plain)
        .presentationBackground(paper).presentationCornerRadius(28)
        .presentationDragIndicator(.visible)
        .presentationDetents(size == .compact || typeSize.isAccessibilitySize
            ? [.large] : [.height(session.singleOneWay ? 475 : 340), .large])
    }

    @ViewBuilder private var radius: some View {
        Toggle("Hold radius", isOn: $session.options.holding)
            .disabled(!session.options.assisted)
        if session.options.holding && session.options.assisted {
            Stepper {
                Text("\(Int(session.options.radius.rounded())) m").monospacedDigit()
            } onIncrement: { step(true) } onDecrement: { step(false) }
        }
        hint(!session.options.assisted ? "Turn on snapping to hold a radius."
             : session.options.holding ? "Tap or drag from a road end to follow this radius."
             : "Drag from the pin at a road end to follow its curve.")
    }

    private func step(_ up: Bool) {
        session.options.radius = stepStreetRadius(radius: session.options.radius, up: up)
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(.caption).lineLimit(nil).foregroundStyle(ink.opacity(0.75)).fixedSize(horizontal: false, vertical: true)
    }
}
