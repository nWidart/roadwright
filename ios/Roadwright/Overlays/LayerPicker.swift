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

    var body: some View {
        Button { open = true } label: {
            ToolLabel(title: "Layers", icon: "square.3.layers.3d", selected: session.overlay != nil)
        }
        .accessibilityLabel("Map layers")
        .accessibilityValue(session.overlay?.layer.title ?? "Off")
        .disabled(session.map == nil)
        .popover(isPresented: $open) {
            ScrollView {
                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 2) {
                    ForEach(MapLayer.allCases.filter { $0 != .live }, id: \.self) { option($0) }
                    option(nil)
                }
                Divider()
                StatisticsLink(session: session) { open = false }
                    .padding(.horizontal, 10)
            }
            .scrollBounceBehavior(.basedOnSize)
            .padding(8).frame(width: 284, height: verticalSize == .compact ? 202 : 310)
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
    @State private var collapsed = false

    private var layer: MapLayer { overlay.layer }
    private var bands: [TrafficScale.Band] { layer.scale.bands }

    private var detail: String {
        if let survey = overlay.survey, let i = overlay.selected {
            let count = survey.corridors[i].count
            return "Corridor \(i + 1)/\(survey.corridors.count) · \(count) worker" + (count == 1 ? "" : "s")
        }
        let count = overlay.counts.reduce(0, +)
        let measure = overlay.freight?.grouped == true ? "Districts · worst supply" : layer.measure
        return "\(measure) · \(count.formatted()) \(layer.unit)" + (count == 1 ? "" : "s")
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
                        }
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .padding(.leading, 10).contentShape(Rectangle())
                    }
                    .accessibilityHint(collapsed ? "Show legend" : "Hide legend")
                    if let filter = overlay.filter {
                        let found = overlay.counts[filter] > 0
                        Button { collapsed = false; session.filterLayer(nil) } label: {
                            Text("All").frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
                        }.accessibilityLabel("Show all groups")
                        Button {
                            collapsed = true
                            session.dismissInspection()
                            session.findNext(in: CGSize(width: proxy.size.width, height: max(60, proxy.size.height - 132)))
                        } label: {
                            Text(found ? "Find next" : "No matches").font(.caption.bold())
                                .padding(.horizontal, 8).frame(minHeight: 44)
                                .background(found ? sun : .clear, in: Capsule())
                                .contentShape(Rectangle())
                        }.disabled(!found)
                    }
                    Button { session.showLayer(nil) } label: {
                        Image(systemName: "xmark").font(.subheadline.bold())
                            .frame(width: 44, height: 44).contentShape(Rectangle())
                    }.accessibilityLabel("Turn off map layer")
                }
                if !collapsed {
                    if layer.isDemand {
                        Picker("Bus demand", selection: Binding(get: { layer }, set: { session.showLayer($0) })) {
                            Text(MapLayer.demand.measure).tag(MapLayer.demand)
                            Text(MapLayer.live.measure).tag(MapLayer.live)
                        }
                        .pickerStyle(.segmented).labelsHidden().padding(.bottom, 4)
                        Text("● Home    ■ Work    ·    Larger marks mean more workers").font(.caption2)
                    }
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
                    .frame(height: 4).clipShape(Capsule()).padding(.top, 3)
                    HStack(spacing: 1) {
                        ForEach(bands.indices, id: \.self) { i in bandButton(i) }
                    }
                    .padding(.vertical, 4)
                }
            }
            .lineLimit(1).minimumScaleFactor(0.7)
            .font(.caption).buttonStyle(.plain)
            .padding(.horizontal, 4).frame(maxWidth: 382)
            .background(paper, in: RoundedRectangle(cornerRadius: 18))
            .shadow(color: ink.opacity(0.18), radius: 4, y: 2)
            .frame(maxWidth: .infinity).padding(.horizontal, 6).padding(.top, 6)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { session.legendHeight = $0 }
            .onDisappear { session.legendHeight = 0 }
        }
    }

    private func bandButton(_ i: Int) -> some View {
        let band = bands[i]
        let active = overlay.filter == i
        return Button { session.filterLayer(i) } label: {
            VStack(spacing: 1) {
                Capsule().fill(Color(cgColor: band.color))
                    .frame(height: 7).overlay(Capsule().strokeBorder(ink, lineWidth: 0.6))
                Text(band.label)
                Text(overlay.counts[i].formatted()).bold()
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
