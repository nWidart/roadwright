import SwiftUI

// The place of a card over the map: at the bottom, or on a phone on its side at
// the right, so that what the card is about shows beside it.
struct MapCard: ViewModifier {
    @Environment(\.verticalSizeClass) private var height

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 8)
            .containerRelativeFrame(.horizontal) { width, _ in
                min(370, height == .compact ? width * 0.46 : width)
            }
            .frame(maxWidth: .infinity, alignment: height == .compact ? .trailing : .center)
    }
}
