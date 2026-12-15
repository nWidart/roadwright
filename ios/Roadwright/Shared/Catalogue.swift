import SwiftUI

struct Catalogue<Info: View, Options: View, Cards: View, Footer: View>: View {
    let title: String
    let tabs: [(String, String)]
    @Binding var category: UInt32
    let selected: UInt32?
    let sheetHeight: CGFloat
    var cardColumns: [GridItem]? = nil
    var alternate: (String, () -> Void)? = nil
    @ViewBuilder let info: Info
    @ViewBuilder let options: Options
    @ViewBuilder let cards: Cards
    @ViewBuilder let footer: Footer
    @Environment(\.dismiss) private var dismiss
    @Environment(\.verticalSizeClass) private var verticalSizeClass
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(spacing: 10) {
            if verticalSizeClass == .compact {
                HStack {
                    categories
                    shortcut
                    close
                }
            } else {
                header
                categories
            }
            options
            models
            footer
        }
        .padding(.horizontal, 14).padding(.top, verticalSizeClass == .compact ? 8 : 16).padding(.bottom, 4)
        .foregroundStyle(ink)
        .buttonStyle(.plain)
        .presentationBackground(paper)
        .presentationCornerRadius(28)
        .presentationDragIndicator(.visible)
        .presentationContentInteraction(.resizes)
        .presentationDetents(typeSize.isAccessibilitySize || verticalSizeClass == .compact
            ? [.large] : [.height(sheetHeight), .large])
    }

    private var header: some View {
        HStack(spacing: 10) {
            Text(title).font(.title2.bold())
            info.font(.caption.bold()).foregroundStyle(ink.opacity(0.72))
            Spacer(minLength: 0)
            shortcut
            close
        }
    }

    @ViewBuilder private var shortcut: some View {
        if let (title, action) = alternate {
            Button(action: action) {
                HStack(spacing: 4) {
                    Text(title)
                    Image(systemName: "chevron.right").font(.caption2.bold())
                }
                .font(.subheadline.bold()).padding(.horizontal, 10).frame(height: 34)
                .background(ink.opacity(0.07), in: Capsule())
                .frame(minHeight: 44).contentShape(Rectangle())
            }
            .fixedSize(horizontal: true, vertical: false)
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
        let columns = typeSize.isAccessibilitySize
            ? [GridItem(.adaptive(minimum: 155), spacing: 9)]
            : cardColumns ?? [GridItem(.adaptive(minimum: 98), spacing: 9)]
        return ScrollViewReader { reader in
            ScrollView {
                LazyVGrid(columns: columns, spacing: 10) {
                    cards
                }
                .padding(2)
            }
            .scrollBounceBehavior(.basedOnSize)
            .onAppear {
                if let model = selected {
                    reader.scrollTo(model, anchor: .center)
                }
            }
        }
        // Roads and Layouts both start at category zero.
        .id(title)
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
}

// Keep the names and counts legible even when the deck is empty.
struct CardPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.7 : 1)
    }
}

extension View {
    func capsuleAction(primary: Bool = true) -> some View {
        font(.headline).fixedSize(horizontal: true, vertical: false)
            .frame(maxWidth: .infinity, minHeight: 48)
            .background(primary ? sun : ink.opacity(0.07), in: Capsule())
            .contentShape(Capsule())
    }

    func catalogueCard(_ selected: Bool) -> some View {
        let border = RoundedRectangle(cornerRadius: 15)
        return background(selected ? sun.opacity(0.28) : .white)
            .clipShape(border)
            .overlay {
                border.stroke(selected ? ink : ink.opacity(0.2), lineWidth: selected ? 2 : 1)
            }
            .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
