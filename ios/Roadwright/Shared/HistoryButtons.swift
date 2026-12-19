import SwiftUI

struct HistoryButtons: View {
    @ObservedObject var session: Session
    var reserveRedo = false

    var body: some View {
        Group {
            Button(action: session.undo) {
                Image(systemName: "arrow.uturn.backward")
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .disabled(!session.canUndo)
            .opacity(session.canUndo ? 1 : 0.32)
            .accessibilityLabel("Undo")
            if reserveRedo || session.canRedo {
                Button(action: session.redo) {
                    Image(systemName: "arrow.uturn.forward")
                        .frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .disabled(!session.canRedo)
                .opacity(session.canRedo ? 1 : 0.32)
                .accessibilityLabel("Redo")
            }
        }
        .font(.subheadline.bold())
        .disabled(session.junction.busy)
    }
}
