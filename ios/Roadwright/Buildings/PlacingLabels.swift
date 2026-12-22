import SwiftUI

// What a building would mean where the finger holds it: homes in reach, how far
// its noise and air could go, and how its people would like the place.
struct PlacingLabels: View {
    let site: BuildingSite

    var body: some View {
        if site.allowed, let chips = site.placing?.chips, let name = chips.first {
            VStack(spacing: 4) {
                Text(name.text).font(.caption.bold())
                ChipRows(spacing: 4) {
                    ForEach(chips.indices.dropFirst(), id: \.self) { PlacingLabel(chip: chips[$0]) }
                }
            }
            .padding(.horizontal, 4)
        } else {
            Text(site.placing?.chips.first?.text ?? site.note)
        }
    }
}

private struct PlacingLabel: View {
    let chip: PlacingChip

    // The sign tells the kind without its colour.
    private var look: (symbol: String, colour: Color)? {
        switch chip.tone {
        case .plain: nil
        case .score: ("face.smiling", Color(paint(0x187054)))
        case .air: ("aqi.medium", Color(paint(0xb23a2e)))
        case .noise: ("speaker.wave.2.fill", Color(paint(0x7a2fc0)))
        }
    }

    var body: some View {
        HStack(spacing: 3) {
            if let look { Image(systemName: look.symbol).accessibilityHidden(true) }
            Text(chip.text).fixedSize(horizontal: false, vertical: true)
        }
        .font(.caption2.bold()).foregroundStyle(look?.colour ?? ink)
        .padding(.horizontal, 7).padding(.vertical, 3)
        .background(.white.opacity(0.75), in: RoundedRectangle(cornerRadius: 9))
    }
}

// Labels side by side, in the middle, with a new row when one is full.
private struct ChipRows: Layout {
    let spacing: CGFloat

    private func rows(_ width: CGFloat, _ views: Subviews) -> [[(view: LayoutSubview, size: CGSize)]] {
        var rows: [[(view: LayoutSubview, size: CGSize)]] = []
        var used: CGFloat = 0
        for view in views {
            var size = view.sizeThatFits(.unspecified)
            if size.width > width { size = view.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
            if rows.isEmpty || used + spacing + size.width > width {
                rows.append([(view, size)])
                used = size.width
            } else {
                rows[rows.count - 1].append((view, size))
                used += spacing + size.width
            }
        }
        return rows
    }

    private func measure(_ row: [(view: LayoutSubview, size: CGSize)]) -> CGSize {
        CGSize(width: row.reduce(-spacing) { $0 + spacing + $1.size.width }, height: row.map(\.size.height).max() ?? 0)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = rows(proposal.width ?? .infinity, subviews).map(measure)
        return CGSize(width: sizes.map(\.width).max() ?? 0,
                      height: sizes.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(0, sizes.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in rows(bounds.width, subviews) {
            let size = measure(row)
            var x = bounds.midX - size.width / 2
            for (view, own) in row {
                view.place(at: CGPoint(x: x, y: y + (size.height - own.height) / 2), proposal: ProposedViewSize(own))
                x += own.width + spacing
            }
            y += size.height + spacing
        }
    }
}
