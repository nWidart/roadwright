import CoreGraphics
import Foundation

struct TownPin: Decodable {
    let id: Int
    let name: String
    let x, y: CGFloat
}

enum Market: Int, Codable, CaseIterable {
    case local, food, craft, tools

    // Rust has the words, in the order of the markets.
    private static let notes = areaMarkets()
    var title: String { Self.notes[rawValue].name }
    var supply: String { Self.notes[rawValue].supply }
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
    // The workplace that the plan of a second town starts from.
    let focus: CGPoint?
    // Who crosses the border of each area, in the words of the web panel.
    var notes: [AreaNotes] = []
    // The blue ring of that plan on the map.
    private(set) var ring: [MapMark] = []

    private enum CodingKeys: CodingKey { case plan, region, areas, plots, focus }

    static func read(_ noted: NotedAreas) throws -> AreaReport {
        var report = try JSONDecoder().decode(AreaReport.self, from: Data(noted.report.utf8))
        report.notes = noted.notes
        report.ring = report.focus.map { [MapMark(label: "Blue ring, for the plan of a second town", at: $0)] } ?? []
        return report
    }

    // Paint without the ring. A new border takes the plan away.
    func marks(painting: Bool) -> [MapMark] { painting ? [] : ring }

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
}

struct AreaError: LocalizedError {
    let reason: String
    var errorDescription: String? { reason }
}
