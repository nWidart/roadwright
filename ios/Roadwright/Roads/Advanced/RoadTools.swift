import SwiftUI

struct RoadTools: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        HighwayActions(session: session)
        card("Copy area", "square.on.square", "Copy, cut and paste", session.bar == .clipboard) {
            session.openClipboard()
        }
        tool(.paint, "paintbrush.fill", "Reserve or reopen a lane")
        tool(.addLane, "road.lanes", "Widen for all traffic")
        tool(.removeLane, "minus.circle", "Remove one kerb lane")
        tool(.addBus, "bus.fill", "Widen for buses")
        tool(.smallBrush, "eraser", "Cut a 12 m strip")
        tool(.largeBrush, "eraser.fill", "Cut a 36 m strip")
        if let slip = Session.roads.first(where: { $0.name == "Slip road" }),
           slip.level <= (session.status?.level ?? 1) {
            card("Roundabout slips", "arrow.triangle.turn.up.right.diamond", "Add matching turns",
                 session.bar == .street && session.roadMode == .slips) {
                session.street(slip, mode: .slips)
            }
        }
        tool(.clearTraffic, "car.side", "Remove vehicles only")
    }

    private func tool(_ mode: RoadMode, _ icon: String, _ detail: String) -> some View {
        card(mode.rawValue, icon, detail, session.bar == .street && session.roadMode == mode) {
            session.street(mode: mode)
        }
    }

    private func card(_ title: String, _ icon: String, _ detail: String, _ active: Bool,
                      action: @escaping () -> Void) -> some View {
        Button {
            action()
            dismiss()
        } label: {
            VStack(spacing: 4) {
                Image(systemName: icon).font(.title2).accessibilityHidden(true)
                Text(title).font(.subheadline.bold())
                Text(detail).font(.caption).foregroundStyle(ink.opacity(0.75))
            }
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity, minHeight: 82)
            .padding(6)
            .catalogueCard(active)
        }
        .buttonStyle(CardPress())
    }
}
