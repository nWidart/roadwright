import SwiftUI

struct BusBack: View {
    @ObservedObject var session: Session
    @State private var discard = false

    var body: some View {
        Group {
            Button {
                if session.transit.draft != nil { discard = true }
                else if session.transit.placing { session.buses(.open) }
                else { session.stopDrawing() }
            } label: {
                Image(systemName: session.transit.editing ? "chevron.left" : "xmark")
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel(session.transit.editing ? "Back" : "Close buses")
            .confirmationDialog("Discard route changes?", isPresented: $discard, titleVisibility: .visible) {
                Button("Discard changes", role: .destructive) { session.buses(.open) }
            }
            if let draft = session.transit.draft {
                Button {
                    session.transit.draft?.undo()
                    session.buses(.preview)
                } label: {
                    Image(systemName: "arrow.uturn.backward")
                        .frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .disabled(!draft.canUndo).accessibilityLabel("Undo stop edit")
            } else {
                HistoryButtons(session: session, playBar: true)
            }
        }
        .font(.subheadline.bold()).disabled(session.transit.busy)
    }
}

struct BusControls: View {
    @ObservedObject var session: Session

    var body: some View {
        Group {
            if let draft = session.transit.draft {
                Label("\(draft.stops.count) stops", systemImage: "bus.fill")
                Spacer(minLength: 0)
                Button("Review") { session.transit.page = .service }
                    .padding(.horizontal, 12).frame(height: 44).background(sun, in: Capsule())
            } else if session.transit.placing {
                Text("Place stop")
                Spacer()
                Button("Done") { session.buses(.open) }.frame(minWidth: 48, minHeight: 44)
            } else {
                Button { session.playing.toggle() } label: {
                    Image(systemName: session.playing ? "pause.fill" : "play.fill").frame(width: 44, height: 44)
                }.accessibilityLabel(session.playing ? "Pause" : "Play")
                Button("Lines") { session.buses(.open) }.frame(minWidth: 52, minHeight: 44)
                Spacer(minLength: 0)
                Button { session.startLine() } label: {
                    Label("New", systemImage: "plus").padding(.horizontal, 10).frame(height: 44)
                        .background(sun, in: Capsule())
                }.accessibilityLabel("New line")
            }
        }.font(.subheadline.bold()).disabled(session.transit.busy)
    }
}

struct BusHint: View {
    @ObservedObject var session: Session
    private var hint: String {
        let state = session.transit
        if let issue = state.problem ?? state.plan?.problem { return issue }
        if state.placing { return "Tap a street to place a stop" }
        if let draft = state.draft {
            if let i = draft.insertAt { return "Tap to insert stop \(i + 1)" }
            if draft.stops.count < 2 { return draft.stops.isEmpty ? "Tap a street or a stop to begin" : "Tap another street or stop" }
            if let plan = state.plan { return "\(plan.demand) direct · \(plan.connections) with a change" }
        }
        return state.focus.flatMap { state.line($0)?.name } ?? "Tap a stop for arrivals"
    }
    var body: some View {
        Text(hint).font(.caption.bold()).multilineTextAlignment(.center)
            .padding(.horizontal, 12).padding(.vertical, 6).background(paper, in: Capsule())
            .frame(maxWidth: 288).allowsHitTesting(false)
    }
}
