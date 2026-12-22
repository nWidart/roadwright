import SwiftUI

struct ToolCaption: View {
    let title: String
    let icon: String

    var body: some View {
        VStack(spacing: 3) {
            Image(systemName: icon).font(.body.bold()).frame(height: 23)
            Text(title).font(.caption.bold()).lineLimit(1).minimumScaleFactor(0.75)
        }
    }
}

struct HistoryButtons: View {
    @ObservedObject var session: Session
    var labelled = false

    @ViewBuilder private func label(_ title: String, _ icon: String) -> some View {
        if labelled {
            ToolCaption(title: title, icon: icon)
                .frame(width: 44, height: 48).contentShape(Rectangle())
        } else {
            Image(systemName: icon).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .frame(width: 44, height: 44).contentShape(Rectangle())
        }
    }

    var body: some View {
        Group {
            Button(action: session.undo) {
                label("Undo", "arrow.uturn.backward")
            }
            .disabled(!session.canUndo)
            .opacity(session.canUndo ? 1 : 0.32)
            .accessibilityLabel("Undo")
            Button(action: session.redo) {
                label("Redo", "arrow.uturn.forward")
            }
            .disabled(!session.canRedo)
            .opacity(session.canRedo ? 1 : 0.32)
            .accessibilityLabel("Redo")
        }
        .font(.subheadline.bold())
        .disabled(session.junction.busy)
    }
}
