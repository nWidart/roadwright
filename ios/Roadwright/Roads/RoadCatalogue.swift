import SwiftUI

struct RoadCatalogue: View {
    @ObservedObject var session: Session
    @Binding var category: UInt32
    @Binding var layoutGroup: UInt32
    @Binding var bothWays: Bool
    @Environment(\.verticalSizeClass) private var verticalSizeClass
    @State private var spacing = 60
    @State private var block = 64
    @State private var mode = RoadMode.draw
    private var showingLayouts: Bool { category == 4 }
    @Environment(\.dismiss) private var dismiss

    static let roadTabs = [
        ("Streets", "arrow.up.arrow.down"), ("One-way", "arrow.up"),
        ("Highways", "road.lanes"),
    ]
    private var level: UInt32 { session.status?.level ?? 1 }

    private var columns: [GridItem]? {
        if showingLayouts { return LayoutCards.columns(layoutGroup, verticalSizeClass) }
        guard category == 3 else { return nil }
        return Array(repeating: GridItem(.flexible(), spacing: 9), count: verticalSizeClass == .compact ? 4 : 2)
    }

    var body: some View {
        Catalogue(title: "Roads",
                  tabs: Self.roadTabs + [("Tools", "wrench.and.screwdriver"), ("Layouts", "arrow.triangle.2.circlepath")],
                  category: $category,
                  selected: showingLayouts ? session.layoutChoice?.index : session.road.index,
                  sheetHeight: 490, cardColumns: columns) {
            ViewThatFits(in: .horizontal) {
                Text("Level \(level) · \(session.status?.budgetLabel ?? "")").fixedSize()
                Text("Level \(level)")
            }
        } options: {
            if showingLayouts {
                Picker("Junction layouts", selection: $layoutGroup) {
                    ForEach(LayoutCards.tabs.indices, id: \.self) { i in
                        Text(LayoutCards.tabs[i].0).tag(UInt32(i))
                    }
                }.pickerStyle(.segmented)
                HStack {
                    Text(LayoutCards.hint(layoutGroup)).font(.subheadline)
                    Spacer(minLength: 0)
                    Button("Edit junctions") {
                        session.junctions()
                        dismiss()
                    }
                    .font(.subheadline.bold()).padding(.horizontal, 10).frame(minHeight: 44)
                    .background(ink.opacity(0.06), in: Capsule())
                }
            } else if category != 3 {
                roadOptions
                if category == 2 {
                    highwayLinks
                }
            }
        } cards: {
            if showingLayouts {
                LayoutCards(session: session, group: layoutGroup).id(layoutGroup)
            } else if category == 3 {
                RoadTools(session: session)
            } else {
                roadCards
            }
        } footer: {
            Divider()
            HStack(spacing: 4) {
                HistoryButtons(session: session)
                Spacer(minLength: 0)
                Button {
                    session.removeRoads()
                    dismiss()
                } label: {
                    Label("Bulldoze", systemImage: "trash")
                        .frame(minHeight: 44).contentShape(Rectangle())
                        .foregroundStyle(Color(red: 0.72, green: 0.16, blue: 0.14))
                }
                .accessibilityLabel("Bulldoze buildings and roads")
                Spacer(minLength: 0)
                if Session.roads.contains(where: { $0.level > level }) {
                    PracticeButton(session: session, load: session.load) {
                        ViewThatFits(in: .horizontal) {
                            Text("All-tools copy").fixedSize()
                            Text("Practice").fixedSize()
                            Image(systemName: "plus.square.on.square")
                        }
                        .padding(.horizontal, 10).frame(minWidth: 44, minHeight: 44)
                        .background(ink.opacity(0.06), in: Capsule())
                    }
                    .accessibilityLabel("All-tools copy")
                }
            }
            .font(.subheadline.bold()).padding(.horizontal, 6)
        }
        .onAppear {
            category = Session.openRoadGroup(category, level: level)
            spacing = session.parallelSpacing
            block = session.blockSize
            if session.bar == .street {
                if session.roadMode.ramp {
                    category = 2
                } else if session.roadMode.standalone {
                    category = 3
                } else if session.roadMode != .reshape {
                    mode = session.roadMode
                    category = session.road.group
                }
            }
            if session.layoutChoice != nil { category = 4 }
        }
        .disabled(session.loading)
        .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
    }

    private var highwayLinks: some View {
        let count = verticalSizeClass == .compact ? 4 : 2
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: count), spacing: 4) {
            if let slip = Session.roads.first(where: { $0.name == "Slip road" }) {
                Group {
                    link(RoadMode.exit.rawValue, "Leave highway") { session.beginRamp(.exit) }
                    link(RoadMode.entrance.rawValue, "Join highway") { session.beginRamp(.entrance) }
                    link(slip.name, "Draw manually") { session.street(slip) }
                }
                .disabled(slip.level > level)
                .opacity(slip.level > level ? 0.45 : 1)
            }
            Button {
                layoutGroup = 1
                category = 4
            } label: {
                linkLabel("Interchanges", "Place a layout")
            }
        }
    }

    private func link(_ title: String, _ detail: String, action: @escaping () -> Void) -> some View {
        Button {
            action()
            dismiss()
        } label: {
            linkLabel(title, detail)
        }
    }

    private func linkLabel(_ title: String, _ detail: String) -> some View {
        VStack(spacing: 1) {
            Text(title).font(.subheadline.bold())
            Text(detail).font(.caption)
        }
        .frame(maxWidth: .infinity, minHeight: 44)
        .background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
    }

    private var modes: some View {
        Picker("Road tool", selection: $mode) {
            ForEach([RoadMode.draw, .upgrade, .reshape, .grid, .parallel], id: \.self) {
                Text($0.rawValue).tag($0)
            }
        }
    }

    private var roadOptions: some View {
        let layout = verticalSizeClass == .compact ? AnyLayout(HStackLayout()) : AnyLayout(VStackLayout())
        return layout {
            ViewThatFits(in: .horizontal) {
                modes.pickerStyle(.segmented).fixedSize(horizontal: true, vertical: false)
                modes.pickerStyle(.menu).frame(minHeight: 44)
            }
            .onChange(of: mode) { _, choice in
                if choice == .reshape {
                    session.street(session.road, mode: .reshape)
                    dismiss()
                }
            }
            if mode == .parallel {
                Picker("Spacing", selection: $spacing) {
                    ForEach([40, 60, 80, 120], id: \.self) { Text("\($0) m").tag($0) }
                }
                .pickerStyle(.segmented)
            } else if mode == .grid {
                Picker("Block width", selection: $block) {
                    ForEach([64, 92, 128], id: \.self) { Text("\($0) m").tag($0) }
                }
                .pickerStyle(.segmented)
            } else if category == 2 && mode == .draw {
                Picker("Divided highways", selection: $bothWays) {
                    Text("Both ways").tag(true)
                    Text("One side").tag(false)
                }
                .pickerStyle(.segmented)
            }
        }
    }

    private var roadCards: some View {
        ForEach(Session.roads.filter { $0.group == category }, id: \.index) { road in
            let paired = mode == .draw && road.divided && bothWays
            let locked = road.level > level
            Button {
                session.street(road, paired: paired, mode: mode, block: block, spacing: spacing)
                dismiss()
            } label: {
                RoadCard(road: road, paired: paired, locked: locked,
                         selected: session.bar == .street && session.roadMode == mode
                            && session.road == road && paired == session.paired)
            }
            .buttonStyle(CardPress())
            .disabled(locked)
        }
    }
}

struct RoadCard: View {
    let road: RoadChoice
    let paired: Bool
    let locked: Bool
    let selected: Bool

    private var lanes: String {
        if paired { return "\(road.forward)+\(road.forward) lanes" }
        if road.backward > 0 { return "\(road.forward)+\(road.backward) lanes" }
        return road.forward == 1 ? "1 lane" : "\(road.forward) lanes"
    }

    var body: some View {
        VStack(spacing: 0) {
            RoadIllustration(road: road, paired: paired)
                .saturation(locked ? 0.1 : 1)
                .frame(height: 84)
                .overlay(alignment: .topTrailing) {
                    if locked {
                        Label("Level \(road.level)", systemImage: "lock.fill")
                            .font(.caption2.bold()).padding(5).background(paper, in: Capsule()).padding(4)
                    } else if selected {
                        Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.palette)
                            .foregroundStyle(ink, sun).padding(5)
                    }
                }
            VStack(spacing: 3) {
                Text(road.name).font(.subheadline.bold()).minimumScaleFactor(0.82)
                Text("\(road.speed) km/h\n\(lanes)").font(.caption).foregroundStyle(ink.opacity(0.77))
            }
            .multilineTextAlignment(.center).padding(4)
            .frame(maxWidth: .infinity, minHeight: 82)
        }
        .catalogueCard(selected)
    }
}

// One arrow per lane. A divided highway has a green median between carriageways.
private struct RoadIllustration: View {
    let road: RoadChoice
    let paired: Bool

    var body: some View {
        Canvas { context, size in
            let forward = Int(road.forward)
            let backward = paired ? forward : Int(road.backward)
            let count = forward + backward
            let gap: CGFloat = paired ? 8 : 0
            let lane = min(16, (size.width - 22 - gap) / CGFloat(max(2, count)))
            let left = (size.width - CGFloat(count) * lane - gap) / 2
            let paint = road.speed >= 120 ? Color.white : ink
            for x in [CGFloat(5), size.width - 5] {
                for y in stride(from: x < 10 ? CGFloat(12) : 26, to: size.height, by: 32) {
                    let crown = CGRect(x: x - 5, y: y - 5, width: 10, height: 10)
                    context.fill(Path(ellipseIn: crown.offsetBy(dx: 1, dy: 2)), with: .color(.green.opacity(0.6)))
                    context.fill(Path(ellipseIn: crown), with: .color(Color(red: 0.36, green: 0.68, blue: 0.28)))
                }
            }
            for i in 0..<count {
                let x = left + CGFloat(i) * lane + (paired && i >= backward ? gap : 0)
                let rect = CGRect(x: x, y: 0, width: lane, height: size.height)
                context.fill(Path(rect), with: .color(Color(cgColor: FlatArt.shared.surface(Float(road.speed) / 3.6).colour)))
                for side in [i, i + 1] {
                    let outer = side == 0 || side == count || (paired && side == backward)
                    if !outer && side == i { continue }
                    var line = Path()
                    let edge = side == i ? rect.minX : rect.maxX
                    line.move(to: CGPoint(x: edge, y: 0))
                    line.addLine(to: CGPoint(x: edge, y: size.height))
                    context.stroke(line, with: .color(outer ? ink : paint.opacity(0.6)),
                                   style: StrokeStyle(lineWidth: outer ? 2 : 1,
                                                      dash: outer || side == backward ? [] : [5, 4]))
                }
                let arrow = Image(systemName: i < backward ? "arrow.down" : "arrow.up")
                context.draw(arrow, in: CGRect(x: rect.midX - 4, y: size.height / 2 - 8, width: 8, height: 16))
            }
        }
        .foregroundStyle(road.speed >= 120 ? Color.white : ink)
        .background(Color(red: 0.73, green: 0.88, blue: 0.54))
    }
}
