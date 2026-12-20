import CoreGraphics
import Foundation

struct TownPin: Decodable {
    let id: Int
    let name: String
    let x, y: CGFloat
}

enum Market: Int, Codable, CaseIterable {
    case local, food, craft, tools

    var title: String {
        switch self {
        case .local: "Local shops"
        case .food: "Food market"
        case .craft: "Craft market"
        case .tools: "Tool market"
        }
    }

    var supply: String {
        switch self {
        case .local: "Shoppers choose nearby shops for everyday visits."
        case .food: "Staff a shop and deliver food. Small shops also accept grain or fish."
        case .craft: "Staff a medium or large shop and deliver copper goods."
        case .tools: "Staff a large shop and deliver steel."
        }
    }
}

// SIMD pairs encode as [x, y], the same layout as the web editor.
typealias AreaCell = SIMD2<Int>
let cellMetres: CGFloat = 25

func areaCell(_ p: CGPoint) -> AreaCell {
    AreaCell(Int(floor(p.x / cellMetres)), Int(floor(p.y / cellMetres)))
}

struct MapArea: Codable, Equatable, Identifiable {
    let id, parent: Int
    var name: String
    var market: Market = .local
    var cells = Set<AreaCell>()

    func contains(_ point: CGPoint) -> Bool { cells.contains(areaCell(point)) }
}

struct AreaReport: Decodable {
    struct Plot: Decodable {
        let pos: CGPoint
        let kind: String
        let places, taken: Int
        let noise, air: Double
        let open: Bool
    }

    struct Settlement: Decodable, Identifiable {
        struct Idea: Decodable {
            let target: Int
            let text: String
        }
        let id, residents, industry, filled, open: Int
        let idea: Idea?
    }

    let plan: String?
    let region: [Settlement]
    var revision: UInt32?
    var townID: UUID?
    let areas: [MapArea]
    let plots: [Plot]
    let commutes, visits: [[CGPoint]]

    func hit(_ p: CGPoint) -> MapArea? {
        areas.first { $0.parent != 0 && $0.contains(p) } ?? areas.first { $0.contains(p) }
    }

    struct Totals {
        var residents = 0, homes = 0, exposed = 0
        var jobs = 0, places = 0, shops = 0, open = 0
    }

    func totals(_ area: MapArea) -> Totals {
        var result = Totals()
        for plot in plots where area.contains(plot.pos) {
            if plot.kind == "home" {
                result.homes += 1
                result.residents += plot.taken
                if plot.noise > 0 || plot.air > 0 { result.exposed += 1 }
            } else {
                result.jobs += plot.taken
                result.places += plot.places
                if plot.kind == "shop" { result.shops += 1 }
                // A shop inside a district follows that district's speciality.
                if plot.open && !areas.contains(where: { $0.parent == area.id && $0.contains(plot.pos) }) {
                    result.open += 1
                }
            }
        }
        return result
    }

    // Workers in/out followed by admitted shoppers in/out, grouped by the other end.
    func connections(_ area: MapArea) -> [String: [Int]] {
        let parent = areas.first { $0.id == area.parent }
        let others = areas.filter { $0.parent == 0 && $0.id != (parent?.id ?? area.id) }
        var rows: [String: [Int]] = [:]
        for (index, pairs) in [commutes, visits].enumerated() {
            for pair in pairs where pair.count == 2 {
                let out = area.contains(pair[0])
                guard out != area.contains(pair[1]) else { continue }
                let other = pair[out ? 1 : 0]
                let name = others.first { $0.contains(other) }?.name
                    ?? (parent?.contains(other) == true ? "Rest of town" : "Unassigned")
                rows[name, default: [0, 0, 0, 0]][index * 2 + (out ? 1 : 0)] += 1
            }
        }
        return rows
    }
}

struct AreaError: LocalizedError {
    let reason: String
    var errorDescription: String? { reason }
}
