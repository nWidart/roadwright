import SwiftUI

// Stay on the map so the clock, Undo, and the next tap all keep working.
struct InspectionSheet: View {
    @ObservedObject var session: Session
    let detail: InspectionDetail
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dynamicTypeSize) private var typeSize

    private var large: Bool { typeSize.isAccessibilitySize }
    // From its pin the card is about the letter, and the title says what the
    // writer is doing. A resident tells their day first.
    private var letterOnly: Bool { session.pickedLetter != nil }
    // Past the normal size the title wraps, so that it still reads whole. So it
    // does when the details do not say it again.
    private var lines: Int? { letterOnly || typeSize > .large ? nil : 1 }

    private var expanded: Bool { session.inspector.expanded }
    private var following: Bool { session.inspector.following }

    var body: some View {
        Group {
            // The largest text can need more than the screen. Then the whole
            // card scrolls, and not the details inside it.
            if large {
                ViewThatFits(in: .vertical) {
                    card(scrolls: false)
                    ScrollView { card(scrolls: false) }.scrollBounceBehavior(.basedOnSize)
                }
            } else {
                card(scrolls: true)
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
        // The tallest card leaves the clock in sight.
        .padding(.top, large ? 56 : 0)
        // Keep a followed vehicle visible in the middle of a short screen.
        .containerRelativeFrame(.horizontal) { width, _ in
            min(370, height == .compact ? width * 0.46 : width)
        }
        .frame(maxWidth: .infinity, alignment: height == .compact ? .trailing : .center)
    }

    private func card(scrolls: Bool) -> some View {
        VStack(spacing: 4) {
            HStack(spacing: 2) {
                if let back = session.inspector.back {
                    Button(action: session.backToBuilding) {
                        Image(systemName: "chevron.left").frame(width: 44, height: 44).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    }.accessibilityLabel("Back to \(back.name)")
                }
                Button { session.inspector.expanded.toggle() } label: {
                    HStack(spacing: 6) {
                        Image(systemName: expanded ? "chevron.down" : "chevron.up").font(.caption.bold())
                            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                        if let building = detail.building, !large {
                            FlatLotPicture(model: building.model, design: session.map?.design(at: building.at) ?? 0)
                                .frame(width: 34, height: 34)
                        }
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
                        .lineLimit(lines).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.leading, 6)
                    .frame(minHeight: 44).contentShape(Rectangle())
                }
                .accessibilityHint(expanded ? "Collapse details" : "Expand details")
                if detail.canFollow && !large { follow }
                Button(action: session.dismissInspection) {
                    Image(systemName: "xmark").frame(width: 44, height: 44).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                }.accessibilityLabel("Close inspection")
            }
            .font(.subheadline.bold())
            // The title keeps the width of the card to wrap in.
            if detail.canFollow && large { follow.frame(maxWidth: .infinity, alignment: .trailing).padding(.trailing, 6) }
            if detail.building != nil {
                (large ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout())) {
                    Button(action: session.moveInspectedBuilding) {
                        Text("Move").frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Move this building")
                    if !large { Divider().frame(height: 22) }
                    Button(role: .destructive, action: session.demolishInspectedBuilding) {
                        Text("Demolish").foregroundStyle(Color(red: 0.72, green: 0.16, blue: 0.14))
                            .frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Demolish this building")
                }
                .font(.subheadline.bold())
            }
            if !detail.frame.noiseRoute.isEmpty { freight }
            if expanded {
                Divider()
                if scrolls {
                    ScrollView { details }.scrollBounceBehavior(.basedOnSize).frame(maxHeight: room)
                } else {
                    details
                }
            }
        }
    }

    // A building has more to say, so its card is taller.
    private var room: CGFloat {
        if detail.building == nil { return height == .compact ? 120 : 250 }
        return height == .compact ? 150 : max(250, session.mapSize.height * 0.4)
    }

    private var follow: some View {
        Button(action: session.toggleFollowing) {
            Text(following ? "Stop" : "Follow").font(.caption.bold())
                .padding(.horizontal, 12).frame(minWidth: 44, minHeight: 44)
                .background(sun, in: Capsule())
        }.accessibilityLabel(following ? "Stop following" : "Follow")
    }

    // The freight that a noise letter is about, alone on the map, or the
    // letter again.
    private var freight: some View {
        VStack(alignment: .leading, spacing: 4) {
            if session.inspector.routeOnly {
                Text("Dashes · observed freight route").font(.footnote).padding(.horizontal, 10)
            }
            Button { session.inspector.toggleRoute() } label: {
                Text(session.inspector.routeOnly ? "Show letter" : "Show freight route").font(.subheadline.bold())
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity, minHeight: 44)
                    .background(ink.opacity(0.07), in: Capsule()).contentShape(Capsule())
            }
        }.padding(.horizontal, 4).padding(.bottom, 2)
    }

    private var details: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let building = detail.building {
                BuildingDetails(session: session, detail: detail, building: building)
            } else if let road = detail.frame.road, let point = session.inspector.pickedPoint {
                RoadDetails(session: session, road: road, point: point)
                Text(detail.frame.note).fixedSize(horizontal: false, vertical: true)
            } else {
                if !letterOnly {
                    Text(detail.frame.note).fixedSize(horizontal: false, vertical: true)
                }
                if let letter = session.selectedLetter {
                    LetterDetails(session: session, letter: letter)
                }
                if detail.canFollow {
                    Text("White ring · current location")
                    if !detail.frame.marks.isEmpty {
                        Text("Green · home   Blue · work   Gold · destination")
                    }
                    if !detail.frame.route.isEmpty { Text("Yellow line · route ahead") }
                    if !detail.frame.noiseRoute.isEmpty {
                        Text("Dashes · observed freight route")
                    } else if !detail.frame.usual.isEmpty {
                        Text("Dashes · usual way to work")
                    }
                }
            }
        }
        .font(.footnote).frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 10).padding(.bottom, 8)
    }
}
