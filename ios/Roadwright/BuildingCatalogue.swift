import SwiftUI

struct BuildingCatalogue: View {
    @ObservedObject var session: Session
    @Binding var category: UInt32
    @Environment(\.dismiss) private var dismiss
    @Environment(\.verticalSizeClass) private var verticalSizeClass
    @Environment(\.dynamicTypeSize) private var typeSize

    private let tabs = [
        ("Homes", "house.fill"), ("Shops", "storefront.fill"),
        ("Offices", "building.2.fill"), ("Production", "gearshape.2.fill"),
    ]

    private var cards: Int? {
        guard session.choices.first?.remaining != nil else { return nil }
        return session.choices.reduce(0) { $0 + Int($1.remaining ?? 0) }
    }

    var body: some View {
        VStack(spacing: 10) {
            if verticalSizeClass == .compact {
                HStack {
                    categories
                    close
                }
            } else {
                header
                categories
            }
            models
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
        .padding(.horizontal, 14).padding(.top, verticalSizeClass == .compact ? 8 : 16).padding(.bottom, 4)
        .foregroundStyle(ink)
        .buttonStyle(.plain)
        .presentationBackground(paper)
        .presentationCornerRadius(28)
        .presentationDragIndicator(.visible)
        .presentationContentInteraction(.resizes)
        .presentationDetents(typeSize.isAccessibilitySize || verticalSizeClass == .compact
            ? [.large] : [.height(cards == nil ? 410 : 464), .large])
    }

    private func pick(_ tool: BuildingTool) {
        session.buildings(tool)
        dismiss()
    }

    private var header: some View {
        HStack(spacing: 10) {
            Text("Buildings").font(.title2.bold())
            Group {
                if let cards {
                    Text(cards == 0 ? "Empty deck" : "\(cards) left")
                } else {
                    Label("Unlimited", systemImage: "infinity")
                }
            }
            .font(.caption.bold()).foregroundStyle(ink.opacity(0.72))
            Spacer()
            close
        }
    }

    private var close: some View {
        Button { dismiss() } label: {
            Image(systemName: "xmark").font(.subheadline.bold())
                .frame(width: 32, height: 32).background(ink.opacity(0.07), in: Circle())
                .frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Close catalogue")
    }

    private var models: some View {
        let minimum: CGFloat = typeSize.isAccessibilitySize ? 155 : 98
        let columns = [GridItem(.adaptive(minimum: minimum), spacing: 9)]
        return ScrollViewReader { reader in
            ScrollView {
                LazyVGrid(columns: columns, spacing: 10) {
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
                }
                .padding(2)
            }
            .scrollBounceBehavior(.basedOnSize)
            .onAppear {
                if case .place(let model) = session.buildingTool {
                    reader.scrollTo(model, anchor: .center)
                }
            }
        }
        .id(category)
    }

    private var categories: some View {
        HStack(spacing: 2) {
            ForEach(tabs.indices, id: \.self) { i in
                let selected = category == UInt32(i)
                Button {
                    category = UInt32(i)
                } label: {
                    VStack(spacing: 4) {
                        Image(systemName: tabs[i].1).font(.body.bold()).accessibilityHidden(true)
                        Text(tabs[i].0).font(.caption.bold()).lineLimit(1).minimumScaleFactor(0.78)
                    }
                    .frame(maxWidth: .infinity, minHeight: 54)
                    .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 13))
                    .contentShape(Rectangle())
                }
                .accessibilityLabel(tabs[i].0)
                .accessibilityAddTraits(selected ? .isSelected : [])
            }
        }
        .padding(3).background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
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

// Keep the names and counts legible even when the deck is empty.
private struct CardPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.7 : 1)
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
        .background(selected ? sun.opacity(0.28) : .white)
        .clipShape(RoundedRectangle(cornerRadius: 15))
        .overlay {
            RoundedRectangle(cornerRadius: 15)
                .stroke(selected ? ink : ink.opacity(0.2), lineWidth: selected ? 2 : 1)
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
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
