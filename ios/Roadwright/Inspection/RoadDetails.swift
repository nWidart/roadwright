import SwiftUI

struct RoadDetails: View {
    @ObservedObject var session: Session
    let road: InspectedRoad
    let point: CGPoint
    @State private var choosingUpgrade = false
    @State private var properties = false

    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 135), spacing: 8)], spacing: 6) {
            action("Add lane", "road.lanes") { session.editInspectedRoad(.addLane) }
            action("Remove lane", "minus.circle") { session.editInspectedRoad(.removeLane) }
            action("Upgrade", "arrow.up.circle") { choosingUpgrade = true }
            action("Reshape", "point.topleft.down.to.point.bottomright.curvepath") {
                session.editInspectedRoad(.reshape)
            }
            action("Remove road", "trash") { session.editInspectedRoad(.remove) }
                .foregroundStyle(.red)
        }
        HStack(spacing: 8) {
            HighwayActions(session: session, road: road.road, point: point)
        }
        DisclosureGroup("Properties", isExpanded: $properties) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Width · \(road.width.formatted()) m")
                Text("Forward lanes · \(road.forward)" + (road.busForward ? " including a bus lane" : ""))
                Text("Reverse lanes · \(road.backward)" + (road.busBackward ? " including a bus lane" : ""))
                Text("Speed limit · \(road.speed) km/h")
            }.frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(minHeight: 44)
        .sheet(isPresented: $choosingUpgrade) {
            RoadUpgrade(session: session, road: road)
        }
    }

    private func action(_ title: String, _ symbol: String, perform: @escaping () -> Void) -> some View {
        Button(action: perform) {
            Label(title, systemImage: symbol).font(.subheadline.bold())
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
        }
    }
}

private struct RoadUpgrade: View {
    @ObservedObject var session: Session
    let road: InspectedRoad
    @State private var group: UInt32 = 0

    var body: some View {
        Catalogue(title: "Upgrade", tabs: RoadCatalogue.roadTabs, category: $group,
                  selected: nil, sheetHeight: 440) {
            Text(road.name)
        } options: {
            Text("Choose a road to preview. Apply confirms the change.")
                .font(.subheadline)
        } cards: {
            ForEach(Session.roads.filter { $0.group == group }, id: \.index) { choice in
                let locked = choice.level > (session.status?.level ?? 1)
                Button {
                    session.editInspectedRoad(.upgrade(choice))
                } label: {
                    RoadCard(road: choice, paired: false, locked: locked, selected: false)
                }
                .buttonStyle(CardPress())
                .disabled(locked)
            }
        } footer: {
            Text("Choose the same one-way road to reverse traffic.").font(.caption)
        }
    }
}
