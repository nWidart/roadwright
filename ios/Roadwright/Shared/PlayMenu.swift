import SwiftUI

struct ToolLabel: View {
    let title: String
    let icon: String
    var selected = false

    var body: some View {
        VStack(spacing: 3) {
            Image(systemName: icon).font(.body.bold()).frame(height: 23)
            Text(title).font(.caption.bold()).lineLimit(1).minimumScaleFactor(0.75)
        }
        .frame(maxWidth: .infinity, minHeight: 48)
        .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 14))
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct PlayMenu: View {
    @ObservedObject var session: Session
    let overview: () -> Void
    let saves: () -> Void
    let settings: () -> Void
    @Environment(\.verticalSizeClass) private var height

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                if session.map != nil {
                    row("Town overview", "chart.bar.fill", overview)
                    row("Towns & districts", "map.fill", hint: "Compare jobs, markets and visits") { session.planningAreas = true }
                    row("Fit town", "scope") {
                        session.camera = nil
                        session.save()
                        session.toggleMenu()
                    }
                    Divider()
                }
                if !session.sandbox {
                    row("Saved games", "folder.fill", saves)
                }
                row("Settings", "gearshape.fill", settings)
                if session.map != nil, let slot = session.slots.first {
                    Divider()
                    Text("Practice").font(.headline).padding(.top, 6)
                    if !session.sandbox {
                        PracticeButton(session: session, load: session.load) {
                            Label("All-tools copy", systemImage: "hammer").capsuleAction()
                        }
                        Text("Keep this layout and practice in a separate autosave.")
                            .font(.subheadline).foregroundStyle(ink.opacity(0.8))
                    }
                    Text("Sandbox changes are discarded when you leave.")
                        .font(.subheadline).foregroundStyle(ink.opacity(0.8))
                        .padding(.top, 6)
                    SandboxButton(slot: slot, exiting: session.sandbox, load: session.load)
                        .padding(.top, 4)
                }
            }
            .padding(12)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: height == .compact ? 160 : 496)
        .background(paper, in: RoundedRectangle(cornerRadius: 24))
    }

    private func row(_ title: String, _ symbol: String, hint: String? = nil, _ action: @escaping () -> Void) -> some View {
        Button {
            session.cue(.tool)
            action()
        } label: {
            HStack(spacing: 12) {
                Image(systemName: symbol).frame(width: 32)
                VStack(alignment: .leading) {
                    Text(title)
                    if let hint { Text(hint).font(.caption) }
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(.secondary)
            }
            .font(.headline).multilineTextAlignment(.leading)
            .frame(minHeight: 44).contentShape(Rectangle())
        }
    }
}
