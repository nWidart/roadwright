import Foundation

// Measure in screen points. A drag stays a drag even if it ends where it began.
struct IdleTap {
    private(set) var origin: CGPoint?

    init(_ point: CGPoint? = nil) { origin = point }

    mutating func cancel() { origin = nil }

    mutating func accepts(_ point: CGPoint) -> Bool {
        guard let origin else { return false }
        if hypot(point.x - origin.x, point.y - origin.y) <= 6 { return true }
        cancel()
        return false
    }
}

// The report comes from the same Rust serializer as the web building panel.
struct BuildingReport: Decodable {
    let id, name, kind: String
    let model: Int
    let at: CGPoint
    let taken, places, shopping, shoppers: Int
    let satisfaction: Float
    let hasTrip: Bool
    let takes: [String]
    let makes, stock: String?
    let supplied: [String]?
    let needs: [Need]
    let people: [Person]

    struct Need: Decodable {
        let title, state, why: String
        let cost: Float
        let fix: String?
        let focus: CGPoint?
    }

    struct Person: Decodable, Identifiable {
        let id, name, doing, feeling: String
        let drive: Float?
        let other: CGPoint?
        let here, works, driving, letter: Bool
    }

    var provisional: Bool { !hasTrip || needs.contains { $0.state == "pending" } }
    var residents: Bool { kind == "home" }
    var occupancy: String { "\(taken) of \(places) \(residents ? "residents" : "workers")" }
}

struct InspectionDetail {
    let frame: InspectionFrame
    let building: BuildingReport?
    let title: String
    let summary: String?

    init(_ frame: InspectionFrame) {
        self.frame = frame
        if frame.report.isEmpty {
            building = nil
        } else {
            let decoder = JSONDecoder()
            decoder.keyDecodingStrategy = .convertFromSnakeCase
            building = try? decoder.decode(BuildingReport.self, from: Data(frame.report.utf8))
        }
        let parts = frame.note.split(separator: "\n", maxSplits: 2)
        title = building?.name ?? parts.first.map(String.init) ?? frame.note
        summary = building?.occupancy ?? parts.dropFirst().first.map(String.init)
    }

    var canFollow: Bool { frame.vehicle != nil || !frame.marks.isEmpty }

    func position(in status: Status, blend: CGFloat) -> CGPoint? {
        if let row = frame.vehicle {
            let i = Int(row) * VehiclePose.stride
            guard i < status.positions.count else { return nil }
            return VehiclePose(positions: status.positions, motion: status.motion, at: i, blend: blend).point
        }
        // Rust always puts the person's current location last, including after arrival.
        let marks = frame.marks
        return marks.isEmpty ? nil : marks.point(marks.count - 3)
    }
}

struct Inspector {
    // A pick may be waiting in the input queue when the player opens a tool.
    var request: UUID?
    var sheet: CGRect?
    var pickedPoint: CGPoint?
    // Close an envelope when answered. Ordinary person inspections stay open.
    var letterWriter: String?
    var detail: InspectionDetail?
    var back: BuildingReport?
    var following = false
    var expanded = false
    var people = false

    mutating func begin(_ pick: InspectionRequest, back: BuildingReport?) -> UUID {
        let id = UUID()
        self = Inspector(request: id, back: back)
        switch pick {
        case .map(let x, let y, _), .road(_, let x, let y):
            pickedPoint = CGPoint(x: CGFloat(x), y: CGFloat(y))
        default: break
        }
        if case .entity = pick {
            expanded = true
            people = back == nil
        }
        return id
    }

    mutating func receive(_ result: InspectionDetail?, for id: UUID) {
        guard request == id else { return }
        guard let result else {
            self = Inspector()
            return
        }
        if detail == nil && result.frame.road != nil { expanded = true }
        detail = result
    }

    // Only a moving subject needs a new frame at every tick.
    func needsRefresh(from tick: UInt64, to next: UInt64) -> Bool {
        guard let detail else { return false }
        return detail.canFollow || tick / 5 != next / 5
    }
}

extension Session {
    func moveInspectedBuilding() {
        guard let building = inspector.detail?.building else { return }
        buildings(.move)
        touch(Stroke(building.at, zoom: camera?.zoom ?? 1), ended: true)
    }

    func inspectPerson(_ id: String) {
        guard let building = inspector.detail?.building else { return }
        inspect(.entity(id: id), back: building)
    }

    func backToBuilding() {
        guard let building = inspector.back else { return }
        inspect(.entity(id: building.id))
    }

    func toggleFollowing() {
        guard inspector.detail?.canFollow == true else { return }
        inspector.following.toggle()
        if inspector.following {
            inspector.expanded = false
            followSelection()
        }
    }

    func stopFollowing() {
        if inspector.following { inspector.following = false }
    }

    func followSelection() {
        guard inspector.following, let status, let point = inspector.detail?.position(in: status, blend: 1)
        else { return }
        focusInspection(point)
    }

    func focusInspection(_ point: CGPoint, zoom: CGFloat = 1.5) {
        let next = Camera(x: point.x, y: point.y, zoom: max(zoom, camera?.zoom ?? 0))
        if camera != next { camera = next }
    }
}

enum InspectedRoadAction: Equatable {
    case addLane, removeLane, reshape, upgrade(RoadChoice), remove
}
