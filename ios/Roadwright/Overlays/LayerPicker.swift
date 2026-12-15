import SwiftUI

private extension TrafficLayer {
    var title: String {
        switch self {
        case .congestion: "Congestion"
        case .flow: "Traffic flow"
        case .usage: "Lane usage"
        }
    }

    var measure: String {
        switch self {
        case .congestion: "Travel time vs free flow (×)"
        case .flow: "Delay per lane (s)"
        case .usage: "Vehicles per lane"
        }
    }
}

struct LayerPicker: View {
    @ObservedObject var session: Session
    @State private var open = false

    var body: some View {
        Button { open = true } label: {
            Image(systemName: "square.3.layers.3d")
                .font(.subheadline.bold()).frame(width: 44, height: 44)
                .background(session.overlay == nil ? .clear : sun, in: Circle())
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Traffic layers")
        .accessibilityValue(session.overlay?.layer.title ?? "Off")
        .disabled(session.map == nil)
        .popover(isPresented: $open) {
            VStack(spacing: 0) {
                option(.congestion)
                option(.flow)
                option(.usage)
                Divider()
                option(nil)
            }
            .padding(8).frame(width: 232)
            .foregroundStyle(ink).buttonStyle(.plain)
            .presentationBackground(paper)
            .presentationCompactAdaptation(.popover)
        }
    }

    private func option(_ layer: TrafficLayer?) -> some View {
        let selected = layer == session.overlay?.layer
        return Button {
            session.showLayer(layer)
            open = false
        } label: {
            HStack {
                VStack(alignment: .leading, spacing: 1) {
                    Text(layer?.title ?? "Off").font(.subheadline.bold())
                    if let layer { Text(layer.measure).font(.caption) }
                }
                Spacer(minLength: 4)
                if selected { Image(systemName: "checkmark").font(.subheadline.bold()) }
            }
            .padding(.horizontal, 10).frame(minHeight: 44)
            .background(selected ? sun : .clear, in: RoundedRectangle(cornerRadius: 12))
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct LayerKey: View {
    let layer: TrafficLayer
    let close: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            VStack(spacing: 3) {
                Text(layer.title + " · " + layer.measure).font(.caption.bold())
                HStack(spacing: 2) {
                    ForEach(layer.scale.bands, id: \.rgb) { band in
                        VStack(spacing: 2) {
                            Capsule().fill(Color(cgColor: band.color))
                                .frame(height: 7).overlay(Capsule().strokeBorder(ink, lineWidth: 0.6))
                            Text(band.label).font(.caption2.weight(.medium))
                        }.frame(maxWidth: .infinity)
                    }
                }
            }
            .lineLimit(1).minimumScaleFactor(0.7)
            .padding(.leading, 12).padding(.vertical, 7)
            .accessibilityElement(children: .combine)
            .allowsHitTesting(false)
            Button(action: close) {
                Image(systemName: "xmark").font(.subheadline.bold())
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .buttonStyle(.plain).accessibilityLabel("Turn off traffic layer")
        }
        .frame(maxWidth: 354)
        .background(paper, in: RoundedRectangle(cornerRadius: 18))
        .shadow(color: ink.opacity(0.18), radius: 4, y: 2)
        .padding(.horizontal, 6).padding(.top, 6)
    }
}
