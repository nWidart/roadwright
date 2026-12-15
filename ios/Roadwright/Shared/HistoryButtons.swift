import SwiftUI

struct HistoryButtons: View {
    @ObservedObject var session: Session
    var playBar = false

    var body: some View {
        Group {
            Button(action: session.undo) {
                Image(systemName: "arrow.uturn.backward")
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .disabled(!session.canUndo)
            .opacity(session.canUndo ? 1 : 0.32)
            .accessibilityLabel("Undo")
            .overlay {
                // Leave the clock and budget in place on the full play bar.
                if playBar && session.canRedo && !session.playing {
                    redo.background(paper, in: Circle()).shadow(color: ink.opacity(0.18), radius: 4)
                        .offset(y: -56)
                }
            }
            if !playBar && session.canRedo { redo }
        }
        .font(.subheadline.bold())
        .disabled(session.junction.busy)
    }

    private var redo: some View {
        Button(action: session.redo) {
            Image(systemName: "arrow.uturn.forward")
                .frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Redo")
    }
}
