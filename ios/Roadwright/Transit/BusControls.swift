import SwiftUI

struct BusBack: View {
    @ObservedObject var session: Session
    @State private var discard = false

    var body: some View {
        Group {
            if let draft = session.transit.draft {
                Button { discard = true } label: {
                    ToolLabel(title: "Cancel", icon: "xmark").frame(width: 56)
                }
                .confirmationDialog("Discard route changes?", isPresented: $discard, titleVisibility: .visible) {
                    Button("Discard changes", role: .destructive) { session.buses(.open) }
                    Button("Keep editing", role: .cancel) {}
                }
                stopEdit("Undo stop edit", "arrow.uturn.backward", draft.canUndo) {
                    session.transit.draft?.undo()
                }
                stopEdit("Redo stop edit", "arrow.uturn.forward", draft.canRedo) {
                    session.transit.draft?.redo()
                }
            } else {
                if !session.transit.placing {
                    Button { session.stopDrawing() } label: {
                        ToolLabel(title: "Close", icon: "xmark").frame(width: 52)
                    }
                    .accessibilityLabel("Close transport")
                }
                HistoryButtons(session: session)
            }
        }
        .font(.subheadline.bold()).disabled(session.transit.busy)
    }

    private func stopEdit(_ title: String, _ symbol: String, _ enabled: Bool,
                          edit: @escaping () -> Void) -> some View {
        Button {
            edit()
            session.buses(.preview)
        } label: {
            Image(systemName: symbol).frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .disabled(!enabled).opacity(enabled ? 1 : 0.32)
        .accessibilityLabel(title)
    }
}

struct BusControls: View {
    @ObservedObject var session: Session

    var body: some View {
        Group {
            if let draft = session.transit.draft {
                Text(draft.stops.count == 1 ? "1 stop" : "\(draft.stops.count) stops").font(.caption.bold())
                Spacer(minLength: 0)
                BusDemandSwitch(session: session)
                Button {
                    session.transit.problem = nil
                    session.transit.page = .service
                } label: {
                    Text("Review").padding(.horizontal, 8).frame(minHeight: 44).background(sun, in: Capsule())
                }
            } else if session.transit.placing {
                Text("Place stop")
                Spacer()
                Button { session.buses(.open) } label: {
                    Text("Done").padding(.horizontal, 12).frame(minHeight: 44).background(sun, in: Capsule())
                }
            } else {
                Button { session.buses(.open) } label: {
                    Text("Lines").frame(minWidth: 48, minHeight: 44).contentShape(Rectangle())
                }
                Spacer(minLength: 0)
                Button { session.startLine() } label: {
                    Label("New", systemImage: "plus").padding(.horizontal, 10).frame(height: 44)
                        .background(sun, in: Capsule())
                }.accessibilityLabel("New line")
            }
        }.font(.subheadline.bold()).disabled(session.transit.busy)
    }
}

// Where people want to go, under the route while it takes shape. It is the
// demand layer of the map, so the switch follows the layer.
private struct BusDemandSwitch: View {
    @ObservedObject var session: Session

    var body: some View {
        let on = session.overlay?.layer == .demand
        Button { session.showLayer(on ? nil : .demand) } label: {
            Label("Bus demand", systemImage: on ? "checkmark.circle.fill" : "circle")
                .padding(.horizontal, 10).frame(minHeight: 44)
                .overlay { Capsule().stroke(ink.opacity(on ? 0.9 : 0.3), lineWidth: on ? 2 : 1) }
                .contentShape(Capsule())
        }
        .accessibilityLabel("Bus demand").accessibilityAddTraits(on ? .isSelected : [])
    }
}

struct BusHint: View {
    @ObservedObject var session: Session
    private var hint: String {
        let state = session.transit
        if let issue = state.problem { return issue }
        if state.placing { return "Tap a street to place a stop" }
        if let draft = state.draft {
            if let issue = state.plan?.problem { return issue }
            if let i = draft.insertAt { return "Tap to insert stop \(i + 1)" }
            if draft.stops.isEmpty { return "Tap a stop or a street near homes" }
            if draft.stops.count == 1 {
                return (state.quote?.stops.first.map { $0 + "\n" } ?? "") + "Tap another stop or a street near jobs"
            }
            if let quote = state.quote { return quote.reach + "\n" + quote.coverage }
        }
        return state.focus.flatMap { state.line($0)?.name } ?? "Tap a stop for arrivals, or a line"
    }
    var body: some View {
        Text(hint).font(.caption.bold()).multilineTextAlignment(.center)
            .padding(.horizontal, 12).padding(.vertical, 6).background(paper, in: Capsule())
            .frame(maxWidth: 288).allowsHitTesting(false)
    }
}
