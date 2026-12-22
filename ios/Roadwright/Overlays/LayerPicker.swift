import SwiftUI

extension MapLayer {
    var title: String {
        switch self {
        case .congestion: "Congestion"
        case .flow: "Traffic flow"
        case .usage: "Lane usage"
        case .logistics: "Logistics"
        case .demand, .live: "Bus demand"
        case .access: "Trip access"
        case .noise: "Noise"
        case .air: "Air pollution"
        case .mood: "Happiness"
        }
    }

    var measure: String {
        switch self {
        case .congestion: "Travel time vs free flow (×)"
        case .flow: "Delay per lane (s)"
        case .usage: "Vehicles per lane"
        case .logistics: "Freight supply"
        case .demand: "Estimated reach"
        case .live: "Commuting now"
        case .access: "Routes for needed trips"
        case .noise, .air: "Penalty"
        case .mood: "Resident mood"
        }
    }

    var unit: String {
        switch self {
        case .congestion: "road"
        case .flow, .usage: "lane"
        case .logistics: "link"
        case .demand, .live: "worker"
        case .access, .noise, .air: "plot"
        case .mood: "home"
        }
    }
}

struct LayerPicker: View {
    @ObservedObject var session: Session
    @Binding var open: Bool
    @Environment(\.verticalSizeClass) private var verticalSize
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        Button { open = true } label: {
            ToolLabel(title: "Layers", icon: "square.3.layers.3d", selected: session.overlay != nil)
        }
        .accessibilityLabel("Map layers")
        .accessibilityValue(session.overlay?.layer.title ?? "Off")
        .disabled(session.map == nil)
        .popover(isPresented: $open) {
            ScrollView {
                // Two names side by side would break in the middle of a word.
                LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: typeSize >= .xxxLarge ? 1 : 2), spacing: 2) {
                    ForEach(MapLayer.allCases.filter { $0 != .live }, id: \.self) { option($0) }
                    option(nil)
                }
                Divider()
                StatisticsLink(session: session) { open = false }
                    .padding(.horizontal, 10)
            }
            .scrollBounceBehavior(.basedOnSize)
            .padding(8).frame(width: typeSize.isAccessibilitySize ? 350 : 284, height: verticalSize == .compact ? 202 : 310)
            .foregroundStyle(ink).buttonStyle(.plain)
            .presentationBackground(paper)
            .presentationCompactAdaptation(.popover)
        }
    }

    private func option(_ layer: MapLayer?) -> some View {
        let active = session.overlay?.layer
        let selected = layer == active || (layer == .demand && active == .live)
        return Button {
            session.showLayer(layer)
            if layer == nil { open = false }
        } label: {
            Text(layer?.title ?? "Off").font(.subheadline.bold())
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 12))
                .contentShape(Rectangle())
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct LayerKey: View {
    let session: Session
    let overlay: TrafficOverlay
    @ObservedObject private var study: MapStudy
    @State private var collapsed = false
    @Environment(\.dynamicTypeSize) private var typeSize

    init(session: Session, overlay: TrafficOverlay) {
        self.session = session
        self.overlay = overlay
        study = session.mapStudy
    }

    private var layer: MapLayer { overlay.layer }
    private var bands: [TrafficScale.Band] { layer.scale.bands }

    // Noise and air show one field of colour until the player opens a group.
    private var showsField: Bool { overlay.hasField && overlay.filter == nil }

    private var detail: String {
        if let survey = overlay.survey, let i = overlay.selected {
            let count = survey.corridors[i].count
            return "Corridor \(i + 1)/\(survey.corridors.count) · \(count) worker" + (count == 1 ? "" : "s")
        }
        if let freight = overlay.freight { return "\(freight.title) · \(freight.total)" }
        let count = overlay.counts.reduce(0, +)
        return "\(layer.measure) · \(count.formatted()) \(layer.unit)" + (count == 1 ? "" : "s")
    }

    private var hint: String {
        if overlay.filter != nil { return "" }
        return overlay.hasField ? study.hint : overlay.freight?.hint ?? ""
    }

    private var large: Bool { typeSize >= .xxLarge }

    private var columns: Int {
        if typeSize.isAccessibilitySize { return 2 }
        if large { return min(3, bands.count) }
        return bands.count > 6 ? 4 : bands.count
    }

    var body: some View {
        GeometryReader { proxy in
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    Button { collapsed.toggle() } label: {
                        HStack(spacing: 6) {
                            Image(systemName: collapsed ? "chevron.down" : "chevron.up")
                            VStack(alignment: .leading, spacing: 1) {
                                Text(layer.title + (overlay.filter.map { " · " + bands[$0].label } ?? ""))
                                    .font(.caption.bold())
                                Text(detail).font(.caption2)
                            }
                            .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                        }
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .padding(.leading, 10).padding(.vertical, large ? 4 : 0).contentShape(Rectangle())
                    }
                    .accessibilityHint(collapsed ? "Show legend" : "Hide legend")
                    if !typeSize.isAccessibilitySize { filterButtons(proxy.size) }
                    Button { session.showLayer(nil) } label: {
                        Image(systemName: "xmark").font(.subheadline.bold())
                            .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Turn off map layer")
                }
                if typeSize.isAccessibilitySize && overlay.filter != nil {
                    HStack(spacing: 0) { filterButtons(proxy.size) }
                }
                if !collapsed {
                    // The largest text needs more room than a phone on its side has.
                    LegendRoom(most: max(120, proxy.size.height * 0.4)) { legend }
                }
            }
            .font(.caption).buttonStyle(.plain)
            .padding(.horizontal, 4).frame(maxWidth: typeSize.isAccessibilitySize ? 520 : 382)
            .background(paper, in: RoundedRectangle(cornerRadius: 18))
            .shadow(color: ink.opacity(0.18), radius: 4, y: 2)
            .frame(maxWidth: .infinity).padding(.horizontal, 6).padding(.top, 6)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { session.legendHeight = $0 }
            .opacity(study.coversKey ? 0 : 1)
            // The key of the next layer has set its own height by now.
            .onDisappear { if session.overlay == nil { session.legendHeight = 0 } }
        }
    }

    @ViewBuilder private func filterButtons(_ room: CGSize) -> some View {
        if let filter = overlay.filter {
            let found = overlay.counts[filter] > 0
            Button { collapsed = false; session.filterLayer(nil) } label: {
                Text("All").frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }.accessibilityLabel("Show all groups")
            Button {
                collapsed = true
                session.dismissInspection()
                session.findNext(in: CGSize(width: room.width, height: max(60, room.height - 132)))
            } label: {
                Text(found ? "Find next" : "No matches").font(.caption.bold())
                    .padding(.horizontal, 8).frame(minHeight: 44)
                    .background(found ? sun : .clear, in: Capsule())
                    .contentShape(Rectangle())
            }.disabled(!found)
        }
    }

    private var legend: some View {
        VStack(spacing: 0) {
            if layer.isDemand {
                Picker("Bus demand", selection: Binding(get: { layer }, set: { session.showLayer($0) })) {
                    Text(MapLayer.demand.measure).tag(MapLayer.demand)
                    Text(MapLayer.live.measure).tag(MapLayer.live)
                }
                .pickerStyle(.segmented).labelsHidden().padding(.bottom, 4)
                words("● Home    ■ Work    ·    Larger marks mean more workers")
            }
            if !hint.isEmpty { words(hint).padding(.bottom, 3) }
            shares.frame(height: showsField ? 7 : 4).clipShape(Capsule()).padding(.top, 3).accessibilityHidden(true)
            if showsField { words("Filter plots by penalty").padding(.top, 5) }
            Grid(horizontalSpacing: 1, verticalSpacing: 1) {
                ForEach(Array(stride(from: 0, to: bands.count, by: columns)), id: \.self) { row in
                    GridRow {
                        ForEach(row..<min(row + columns, bands.count), id: \.self) { i in bandButton(i) }
                    }
                }
            }
            .padding(.vertical, 4)
        }
    }

    private func words(_ text: String) -> some View {
        Text(text).font(.caption2).multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true).padding(.horizontal, 6)
    }

    // How the field gets darker, or how many are in each group.
    @ViewBuilder private var shares: some View {
        if showsField {
            let ends = (layer == .air ? [0xff9014, 0xff1e14] : [0x9049ef, 0x4a0dcd]).map { Color(cgColor: FlatArt.colour($0)) }
            LinearGradient(stops: [.init(color: paper, location: 0), .init(color: ends[0], location: 0.1),
                                   .init(color: ends[1], location: 1)], startPoint: .leading, endPoint: .trailing)
        } else {
            Canvas { context, size in
                var x: CGFloat = 0
                let total = max(1, overlay.counts.reduce(0, +))
                for (i, count) in overlay.counts.enumerated() {
                    let width = size.width * CGFloat(count) / CGFloat(total)
                    let rect = CGRect(x: x, y: 0, width: width, height: size.height)
                    context.fill(Path(rect), with: .color(Color(cgColor: bands[i].color)))
                    x += width
                }
            }
        }
    }

    private func bandButton(_ i: Int) -> some View {
        let band = bands[i]
        let active = overlay.filter == i
        return Button { session.filterLayer(i) } label: {
            VStack(spacing: 1) {
                Capsule().fill(Color(cgColor: band.color))
                    .frame(height: 7).overlay(Capsule().strokeBorder(ink, lineWidth: 0.6))
                Text(band.label).lineLimit(large ? 2 : 1).minimumScaleFactor(0.7).multilineTextAlignment(.center)
                Text(overlay.counts[i].formatted()).bold().lineLimit(1).minimumScaleFactor(0.7)
            }
            .font(.caption2).padding(.horizontal, 2)
            .frame(maxWidth: .infinity, minHeight: 44)
            .background(active ? sun : .clear, in: RoundedRectangle(cornerRadius: 9))
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(active ? .isSelected : [])
        .accessibilityHint(active ? "Show all" : "Show only this group")
    }
}

// As tall as what it holds, up to a limit. Then it scrolls.
private struct LegendRoom<Content: View>: View {
    let most: CGFloat
    @ViewBuilder let content: Content
    @State private var height: CGFloat = 0

    var body: some View {
        ScrollView {
            content.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(most, height))
    }
}
