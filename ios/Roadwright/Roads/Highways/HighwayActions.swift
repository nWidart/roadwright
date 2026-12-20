import SwiftUI

struct HighwayActions: View {
    @ObservedObject var session: Session
    var road: UInt32?
    var point: CGPoint?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        if session.offersRamps(on: road), let slip = Session.roads.first(where: { $0.name == "Slip road" }),
           slip.level <= (session.status?.level ?? 1) {
            action(.exit, "arrow.up.right", "Leave the highway")
            action(.entrance, "arrow.up.left", "Join the highway")
        }
    }

    private func action(_ mode: RoadMode, _ icon: String, _ detail: String) -> some View {
        Button {
            session.beginRamp(mode, road: road, point: point)
            if point == nil { dismiss() }
        } label: {
            VStack(spacing: 4) {
                Image(systemName: icon).font(.title2).accessibilityHidden(true)
                Text(mode.rawValue).font(.subheadline.bold())
                Text(detail).font(.caption).foregroundStyle(ink.opacity(0.75))
            }
            .frame(maxWidth: .infinity, minHeight: 82)
            .padding(6)
            .catalogueCard(session.bar == .street && session.roadMode == mode)
        }
        .buttonStyle(CardPress())
    }
}

struct InterchangeRotation: View {
    @ObservedObject var session: Session

    var body: some View {
        if session.layout.released, session.layout.preview?.aligned == false {
            Menu {
                ForEach([-90, -15, -5, -1, 1, 5, 15, 90], id: \.self) { degrees in
                    Button("\(degrees > 0 ? "+" : "")\(degrees)°") { session.rotateInterchange(by: degrees) }
                }
            } label: {
                Image(systemName: "rotate.right")
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
                    .accessibilityHidden(true)
            }
            .accessibilityLabel("Rotate interchange")
            .accessibilityValue("\(session.interchangeDegrees)°")
        }
    }
}
