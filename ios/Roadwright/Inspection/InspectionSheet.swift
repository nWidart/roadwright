import SwiftUI

// Stay on the map so the clock, Undo, and the next tap all keep working.
struct InspectionSheet: View {
    @ObservedObject var session: Session
    let detail: InspectionDetail
    @Environment(\.verticalSizeClass) private var height

    private var expanded: Bool { session.inspector.expanded }
    private var following: Bool { session.inspector.following }

    var body: some View {
        VStack(spacing: 4) {
            HStack(spacing: 2) {
                if let back = session.inspector.back {
                    Button(action: session.backToBuilding) {
                        Image(systemName: "chevron.left").frame(width: 44, height: 44)
                    }.accessibilityLabel("Back to \(back.name)")
                }
                Button { session.inspector.expanded.toggle() } label: {
                    HStack(spacing: 6) {
                        Image(systemName: expanded ? "chevron.down" : "chevron.up").font(.caption.bold())
                        VStack(alignment: .leading, spacing: 2) {
                            Text(detail.frame.road?.name ?? detail.title).font(.subheadline.bold())
                            if let road = detail.frame.road {
                                Text("\(road.forward) forward · \(road.backward) reverse · \(road.speed) km/h")
                                    .font(.caption.bold())
                            }
                            if let summary = detail.summary {
                                Text(summary).font(.caption)
                            }
                        }
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.leading, 6)
                    .frame(minHeight: 44).contentShape(Rectangle())
                }
                .accessibilityHint(expanded ? "Collapse details" : "Expand details")
                if detail.canFollow {
                    Button(action: session.toggleFollowing) {
                        Text(following ? "Stop" : "Follow").font(.caption.bold())
                            .padding(.horizontal, 12).frame(minWidth: 44, minHeight: 44)
                            .background(sun, in: Capsule())
                    }.accessibilityLabel(following ? "Stop following" : "Follow")
                }
                Button(action: session.dismissInspection) {
                    Image(systemName: "xmark").frame(width: 44, height: 44)
                }.accessibilityLabel("Close inspection")
            }
            .font(.subheadline.bold())
            if detail.building != nil {
                HStack {
                    Button(action: session.moveInspectedBuilding) {
                        Text("Move").frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Move this building")
                    Divider().frame(height: 22)
                    Button(role: .destructive, action: session.demolishInspectedBuilding) {
                        Text("Demolish").foregroundStyle(Color(red: 0.72, green: 0.16, blue: 0.14))
                            .frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Demolish this building")
                }
                .font(.subheadline.bold())
            }
            if expanded {
                Divider()
                ScrollView {
                    VStack(alignment: .leading, spacing: 10) {
                        if let building = detail.building {
                            BuildingDetails(session: session, building: building)
                        } else if let road = detail.frame.road, let point = session.inspector.pickedPoint {
                            RoadDetails(session: session, road: road, point: point)
                            Text(detail.frame.note).fixedSize(horizontal: false, vertical: true)
                        } else {
                            if let letter = session.selectedLetter {
                                LetterDetails(session: session, letter: letter)
                            }
                            Text(detail.frame.note).fixedSize(horizontal: false, vertical: true)
                            if detail.canFollow {
                                Text("White ring · current location")
                                if !detail.frame.marks.isEmpty {
                                    Text("Green · home   Blue · work   Gold · destination")
                                }
                                if !detail.frame.route.isEmpty { Text("Yellow line · route ahead") }
                                if !detail.frame.usual.isEmpty { Text("Dashes · usual way to work") }
                            }
                        }
                    }
                    .font(.footnote).frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 10).padding(.bottom, 8)
                }
                .scrollBounceBehavior(.basedOnSize)
                .frame(maxHeight: height == .compact ? 120 : 250)
            }
        }
        .buttonStyle(.plain)
        .padding(6).background(paper, in: RoundedRectangle(cornerRadius: 22))
        .shadow(color: ink.opacity(0.22), radius: 5, y: 2)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frame in
            session.inspector.sheet = frame
        }
        .id(session.inspector.request)
        .padding(.horizontal, 8)
        // Keep a followed vehicle visible in the middle of a short screen.
        .containerRelativeFrame(.horizontal) { width, _ in
            min(370, height == .compact ? width * 0.46 : width)
        }
        .frame(maxWidth: .infinity, alignment: height == .compact ? .trailing : .center)
    }
}
