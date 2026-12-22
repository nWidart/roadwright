import CoreGraphics
import Foundation

struct TrafficScale {
    struct Band {
        let lower: Float
        let rgb: Int
        let label: String

        var color: CGColor {
            CGColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
                blue: CGFloat(rgb & 255) / 255, alpha: 1)
        }
    }
    let bands: [Band]

    func group(_ value: Float) -> Int {
        bands.lastIndex { value >= $0.lower } ?? -1
    }

    private static let colours = [0x8fe07a, 0xdcea5c, 0xffd43b, 0xff9530, 0xee4a3c, 0xa3215a]

    private static func ranges(_ lower: [Float]) -> TrafficScale {
        let labels = lower.map { $0.formatted() }
        return TrafficScale(bands: lower.indices.map { i in
            let label: String
            if i == 0 { label = "<" + labels[1] }
            else if i == lower.count - 1 { label = "≥" + labels[i] }
            else { label = labels[i] + "–" + labels[i + 1] }
            return Band(lower: lower[i], rgb: colours[i], label: label)
        })
    }

    static let congestion = ranges([0, 1.25, 1.6, 2.2, 3, 5])
    static let flow = ranges([0, 6, 12, 20, 35, 60])
    static let usage = TrafficScale(bands: [
        Band(lower: 0, rgb: 0xadb5bd, label: "Empty"),
        Band(lower: 1, rgb: 0x4dabf7, label: "1–2"),
        Band(lower: 3, rgb: 0x845ef7, label: "3–5"),
        Band(lower: 6, rgb: 0xf06595, label: "6+"),
    ])
}

enum MapLayer: CaseIterable {
    case congestion, flow, usage, logistics, demand, live, access, noise, air, mood

    var isDemand: Bool { self == .demand || self == .live }

    // Keep lanes current every step. Survey the whole town every ten
    // steps, including when a fast batch crosses the boundary.
    func needsRefresh(from tick: UInt64, to next: UInt64) -> Bool {
        switch self {
        case .congestion, .flow, .usage: true
        default: tick / 10 != next / 10
        }
    }

    var scale: TrafficScale {
        switch self {
        case .congestion: return .congestion
        case .flow: return .flow
        case .usage: return .usage
        case .logistics: return TrafficScale([
            (-3, 0xbd254a, "No route"), (-2.5, 0x868e96, "Buyer full"), (-1.5, 0xb4babb, "Could supply"),
            (-0.5, 0x4dabf7, "On the way"), (Float(Double.ulpOfOne), 0xee4a3c, "Poor"),
            (0.3, 0xffd43b, "Delayed"), (0.7, 0x51cf66, "Flowing")])
        case .demand: return TrafficScale([
            (0, 0xff665e, "No link"), (1, 0xffc64a, "1 change"), (2, 0x24d4b0, "Direct")])
        case .live: return TrafficScale([
            (0, 0x4bddb1, "Walking"), (1, 0xff924d, "Driving"), (2, 0x9676ff, "On bus")])
        case .access: return TrafficScale([
            (-1, 0xb4babb, "Unknown"), (0, 0x51cf66, "Has route"), (1, 0xee4a3c, "Blocked")])
        case .noise, .air: return TrafficScale([
            (-1, 0xb4babb, "N/A"), (0, 0x51cf66, "None"),
            (Float(Double.ulpOfOne), 0xffd43b, "<10%"), (0.1, 0xee4a3c, "≥10%")])
        case .mood: return TrafficScale([
            (0, 0xee4a3c, "Bored"), (0.4, 0xffd43b, "All right"), (0.7, 0x8fe07a, "Happy")])
        }
    }
}

private extension TrafficScale {
    init(_ bands: [(Float, Int, String)]) {
        self.init(bands: bands.map { Band(lower: $0.0, rgb: $0.1, label: $0.2) })
    }
}
