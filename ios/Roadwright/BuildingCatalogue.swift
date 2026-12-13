import SwiftUI

struct BuildingCatalogue: View {
    @ObservedObject var session: Session
    @Binding var category: UInt32
    @Environment(\.dismiss) private var dismiss

    private let tabs = [
        ("Homes", "house.fill"), ("Shops", "storefront.fill"),
        ("Offices", "building.2.fill"), ("Production", "gearshape.2.fill"),
    ]

    private var cards: Int? {
        guard session.choices.first?.remaining != nil else { return nil }
        return session.choices.reduce(0) { $0 + Int($1.remaining ?? 0) }
    }

    var body: some View {
        Catalogue(title: "Buildings", tabs: tabs, category: $category,
                  selected: selected, sheetHeight: cards == nil ? 410 : 464) {
            Group {
                if let cards {
                    Text(cards == 0 ? "Empty deck" : "\(cards) left")
                } else {
                    Label("Unlimited", systemImage: "infinity")
                }
            }
        } options: {
            EmptyView()
        } cards: {
            ForEach(session.choices.filter { $0.kind == category }, id: \.model) { choice in
                Button {
                    pick(.place(choice.model))
                } label: {
                    BuildingCard(choice: choice, selected: session.buildingTool == .place(choice.model))
                }
                .buttonStyle(CardPress())
                .disabled(!choice.available)
                .accessibilityLabel(choice.shortName)
                .accessibilityValue(choice.remaining.map { "\($0) left" } ?? "Unlimited")
                .accessibilityHint(choice.facts)
            }
        } footer: {
            if cards != nil {
                Button {
                    category = 0
                    dismiss()
                    session.load(.unlimited)
                } label: {
                    Label("Copy with unlimited buildings", systemImage: "plus.square.on.square")
                        .font(.subheadline.bold()).frame(maxWidth: .infinity, minHeight: 44)
                        .background(cards == 0 ? sun : ink.opacity(0.06), in: Capsule())
                }
            }
            Divider()
            actions
        }
    }

    private var selected: UInt32? {
        if case .place(let model) = session.buildingTool { return model }
        return nil
    }

    private func pick(_ tool: BuildingTool) {
        session.buildings(tool)
        dismiss()
    }

    private var actions: some View {
        HStack {
            Button { session.undo() } label: {
                Label("Undo", systemImage: "arrow.uturn.backward")
                    .frame(minHeight: 44).contentShape(Rectangle())
            }
            .disabled(!session.canUndo).opacity(session.canUndo ? 1 : 0.4)
            Spacer()
            Button { pick(.move) } label: {
                Label("Move", systemImage: "arrow.up.and.down.and.arrow.left.and.right")
                    .frame(minHeight: 44).contentShape(Rectangle())
            }
            Spacer()
            Button { pick(.remove) } label: {
                Label("Remove", systemImage: "trash")
                    .frame(minHeight: 44).contentShape(Rectangle())
                    .foregroundStyle(Color(red: 0.72, green: 0.16, blue: 0.14))
            }
        }
        .font(.subheadline.bold()).padding(.horizontal, 6)
    }
}

private struct BuildingCard: View {
    let choice: BuildingChoice
    let selected: Bool

    var body: some View {
        VStack(spacing: 0) {
            miniature.saturation(choice.available ? 1 : 0.12)
            VStack(spacing: 4) {
                Text(choice.shortName).font(.subheadline.bold()).minimumScaleFactor(0.83)
                Text(choice.summary).font(.caption).foregroundStyle(ink.opacity(0.77))
            }
            .multilineTextAlignment(.center).padding(5)
            .frame(maxWidth: .infinity, minHeight: choice.kind == 3 ? 98 : 72)
        }
        .catalogueCard(selected)
    }

    private var miniature: some View {
        VStack(spacing: 0) {
            Image("lot-\(choice.model)").resizable().scaledToFit()
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                .padding(.horizontal, 8).padding(.top, 12)
            Rectangle().fill(paper).frame(height: 8)
                .overlay {
                    GeometryReader { proxy in
                        Path { path in
                            path.move(to: CGPoint(x: 0, y: 4))
                            path.addLine(to: CGPoint(x: proxy.size.width, y: 4))
                        }.stroke(ink.opacity(0.3), style: StrokeStyle(lineWidth: 1, dash: [6, 4]))
                    }
                }
        }
        .frame(height: choice.kind == 3 ? 78 : 94)
        .background(Color(red: 0.73, green: 0.88, blue: 0.54))
        .overlay(alignment: .topTrailing) {
            if let remaining = choice.remaining {
                Text(remaining == 0 ? "None left" : "×\(remaining)").font(.caption.bold())
                    .padding(.horizontal, 6).padding(.vertical, 3)
                    .background(paper, in: Capsule()).padding(5)
            } else if selected {
                Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.palette)
                    .foregroundStyle(ink, sun).padding(6)
            }
        }
    }
}
