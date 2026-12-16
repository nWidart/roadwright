import Foundation

// Rust decides which commutes are possible and which are happening now.
// Match map/demand-survey.ts when combining markers on the small screen.
final class DemandSurvey {
    static func districtSize(_ zoom: CGFloat) -> CGFloat {
        switch zoom {
        case ..<0.1: 1200
        case ..<0.2: 600
        case ..<0.5: 250
        case ..<1: 100
        case ..<1.8: 50
        default: 0
        }
    }

    struct Cell: Hashable {
        let x, y: CGFloat
        init(_ at: CGPoint, _ size: CGFloat) {
            x = size == 0 ? at.x : floor(at.x / size)
            y = size == 0 ? at.y : floor(at.y / size)
        }
    }

    struct Site: Hashable {
        let cell: Cell
        let home: Bool
    }

    struct Marker {
        let home: Bool
        var at = CGPoint.zero
        var count = 0
        var bands = [0, 0, 0]
        var band: Int { bands.firstIndex(of: bands.max()!)! }

        mutating func add(_ point: CGPoint, band: Int) {
            bands[band] += 1
            count += 1
            at.x += (point.x - at.x) / CGFloat(count)
            at.y += (point.y - at.y) / CGFloat(count)
        }
    }

    struct Route: Hashable {
        let home, work: Cell
        let band: Int
    }

    struct Corridor {
        let key: Route
        let home, work: CGPoint
        var count = 0
        var members: [Site: Marker] = [:]
    }

    private let workers: [Int32]
    let size: CGFloat
    private(set) var markers = [Marker]()
    private(set) var corridors = [Corridor]()
    private(set) var counts = [0, 0, 0]

    // A worker changing travel mode leaves estimated reach unchanged.
    func matches(_ next: [Int32], live: Bool) -> Bool {
        guard workers.count == next.count else { return false }
        if live { return workers == next }
        return workers.indices.allSatisfy { $0 % 4 == 3 || workers[$0] == next[$0] }
    }

    init(buildings: [Float], workers: [Int32], live: Bool, size: CGFloat, filter: Int?) {
        self.size = size
        self.workers = workers
        // Opposite corners of each focused cell must be within one 100 m walk.
        let reach = min(size, 100 / sqrt(2))
        var routes = [Route: Int]()
        var sites = [Site: Int]()
        for i in stride(from: 0, to: workers.count, by: 4) {
            let band = Int(workers[i + (live ? 3 : 2)])
            guard band >= 0 else { continue }
            counts[band] += 1
            guard filter == nil || filter == band else { continue }
            let home = buildings.point(Int(workers[i]) * 6)
            let work = buildings.point(Int(workers[i + 1]) * 6)
            let key = Route(home: Cell(home, reach), work: Cell(work, reach), band: band)
            let index = routes[key] ?? corridors.count
            if index == corridors.count {
                routes[key] = index
                corridors.append(Corridor(key: key, home: home, work: work))
            }
            corridors[index].count += 1
            for (at, isHome) in [(home, true), (work, false)] {
                let site = Site(cell: Cell(at, 0), home: isHome)
                corridors[index].members[site, default: Marker(home: isHome)].add(at, band: band)
                let area = Site(cell: Cell(at, size), home: isHome)
                let marker = sites[area] ?? markers.count
                if marker == markers.count {
                    sites[area] = marker
                    markers.append(Marker(home: isHome))
                }
                markers[marker].add(at, band: band)
            }
        }
        corridors.sort { $0.count > $1.count }
    }
}
