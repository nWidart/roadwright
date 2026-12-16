import SwiftUI

struct RoadTools: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        tool(.paint, "paintbrush.fill", "Reserve or reopen a lane")
        tool(.addLane, "road.lanes", "Widen for all traffic")
        tool(.addBus, "bus.fill", "Widen for buses")
        tool(.clearTraffic, "car.side", "Remove vehicles only")
    }

    private func tool(_ mode: RoadMode, _ icon: String, _ detail: String) -> some View {
        Button {
            session.street(mode: mode)
            dismiss()
        } label: {
            VStack(spacing: 4) {
                Image(systemName: icon).font(.title2).accessibilityHidden(true)
                Text(mode.rawValue).font(.subheadline.bold())
                Text(detail).font(.caption).foregroundStyle(ink.opacity(0.75))
            }
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity, minHeight: 82)
            .padding(6)
            .catalogueCard(session.bar == .street && session.roadMode == mode)
        }
        .buttonStyle(CardPress())
    }
}
