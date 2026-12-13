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
