import Foundation

extension BuildingChoice {
    var available: Bool { remaining != 0 }
    var shortName: String {
        name.replacingOccurrences(of: " residential", with: " home")
            .replacingOccurrences(of: " commercial", with: " shop")
    }

    // Shops have two capacities. Producers show terrain and workers,
    // or workers and the recipe. Keep the full facts for VoiceOver.
    var summary: String {
        facts.components(separatedBy: " · ").prefix(kind == 1 || kind == 3 ? 2 : 1)
            .joined(separator: "\n")
    }
}

enum BuildingTool: Hashable {
    case place(UInt32)
    case move
    case remove
}

extension BuildingSite {
    // The limits to draw beside an open layer of the map.
    func shownReach(_ layer: MapLayer?) -> [PlacingReach] {
        (placing?.reach ?? []).filter { layer == .noise ? $0.noise : layer == .air ? !$0.noise : true }
    }

    // Let the magnifier leave a clear view from the finger to each source.
    func sourceLines(from finger: CGPoint, screen: (CGPoint) -> CGPoint) -> [[CGPoint]] {
        sources.compactMap { source in
            guard source.active else { return nil }
            let center = CGPoint(x: CGFloat(source.x), y: CGFloat(source.y))
            return [finger, screen(center)]
        }
    }
}
