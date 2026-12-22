import SwiftUI

struct ClipboardHint: View {
    @ObservedObject var session: Session
    private var tool: ClipboardTool { session.clipboard }

    var body: some View {
        VStack(spacing: 4) {
            Text(hint).font(.caption.bold()).multilineTextAlignment(.center)
                .foregroundStyle(tool.pasting && tool.preview?.allowed == false ? Color.red : ink)
                .padding(.horizontal, 12).padding(.vertical, 6)
                .background(paper, in: RoundedRectangle(cornerRadius: 16))
                .allowsHitTesting(false)
            if !tool.pasting {
                HStack(spacing: 2) {
                    filter("Roads", tool.preview?.segments, tool.roads) {
                        session.filterClipboard(roads: !tool.roads, buildings: tool.buildings)
                    }
                    filter("Buildings", tool.preview?.buildings, tool.buildings) {
                        session.filterClipboard(roads: tool.roads, buildings: !tool.buildings)
                    }
                    if tool.hasCopy {
                        Button(action: session.resumePaste) {
                            Image(systemName: "doc.on.clipboard").frame(width: 44, height: 44)
                        }.accessibilityLabel("Paste previous copy")
                    }
                }
                .buttonStyle(.plain)
                .disabled(tool.busy || tool.moving)
                .padding(3).background(paper, in: Capsule())
            }
        }
        .frame(maxWidth: 346)
    }

    private func filter(_ name: String, _ count: UInt32?, _ on: Bool,
                        action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 4) {
                Image(systemName: on ? "checkmark.circle.fill" : "circle")
                Text(name)
                if let count { Text("\(count)") }
            }
            .font(.subheadline.bold()).lineLimit(1).minimumScaleFactor(0.75)
            .frame(maxWidth: .infinity, minHeight: 44)
            .background(on ? sun : .clear, in: Capsule()).contentShape(Rectangle())
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var hint: String {
        if tool.pasting {
            let contents = tool.contents ?? ""
            guard let draft = tool.preview else { return "\(contents) · Tap or drag to preview" }
            return draft.allowed ? "\(contents) · $\(draft.cost)" + upkeepNote(draft.upkeep) : draft.note
        }
        if !tool.roads && !tool.buildings { return "Choose roads, buildings or both" }
        if tool.first != nil && !tool.moving { return "Tap the opposite corner" }
        if let draft = tool.preview {
            guard draft.allowed else { return "No whole items selected · Try a larger box" }
            return draft.cost < 0 ? "Cut refunds $\(-draft.cost)\(upkeepNote(draft.upkeep)) · Copy keeps the original"
                : "Copy keeps the original"
        }
        return "Drag or tap two corners · Pan and zoom with two fingers"
    }
}

struct ClipboardActions: View {
    @ObservedObject var session: Session
    @State private var cutting: ClipboardPreview?
    private var tool: ClipboardTool { session.clipboard }

    var body: some View {
        if tool.pasting {
            action("New box", enabled: true, perform: session.newSelection)
                .accessibilityLabel("New selection")
            action("Paste", enabled: tool.canPaste, primary: true, perform: session.pasteArea)
        } else {
            action("Cut", enabled: tool.canTake) { cutting = tool.preview }
                .foregroundStyle(Color(red: 0.72, green: 0.16, blue: 0.14))
                .confirmationDialog("Cut this selection?", isPresented: Binding(
                    get: { cutting != nil }, set: { if !$0 { cutting = nil } }
                ), titleVisibility: .visible, presenting: cutting) { draft in
                    Button("Cut", role: .destructive) { session.takeArea(cut: true, id: draft.id) }
                    Button("Cancel", role: .cancel) {}
                } message: { draft in
                    Text(draft.summary + (draft.plots.isEmpty
                        ? "\nThe selected roads will be removed."
                        : "\nResidents leave and workers lose their jobs. Undo restores empty buildings."))
                }
            action("Copy", enabled: tool.canTake, primary: true) {
                if let draft = tool.preview { session.takeArea(cut: false, id: draft.id) }
            }
        }
    }

    private func action(_ title: String, enabled: Bool, primary: Bool = false,
                        perform: @escaping () -> Void) -> some View {
        Button(action: perform) {
            Text(title).font(.subheadline.bold()).frame(maxWidth: .infinity, minHeight: 44)
                .background(primary && enabled ? sun : .clear, in: Capsule()).contentShape(Rectangle())
        }
        .disabled(!enabled).opacity(enabled ? 1 : 0.4)
    }
}
