import CoreGraphics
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
        let here, works, driving, letter, stuck: Bool
    }

    var residents: Bool { kind == "home" }
}

// A resident or a worker in the list of a building, with the words of the
// web panel.
struct PersonRow: Identifiable {
    let person: BuildingReport.Person
    let notes: PersonNotes

    var id: String { person.id }
    var spoken: String { notes.label + (person.letter ? " Has an open letter." : "") }
}

// The people of one building in the order of their rows. Rust lists those
// worst off first. That order stays while the player looks at the building,
// also when they go to one of its people and back, so that no row moves
// under a finger. New people come last.
struct PeopleOrder: Equatable {
    private(set) var building = ""
    private(set) var ids: [String] = []

    mutating func show(_ people: [String], of building: String) {
        let kept = building == self.building ? ids.filter(Set(people).contains) : []
        self.building = building
        ids = kept + people.filter { !kept.contains($0) }
    }
}

// Make one per answer from Rust. The map draws it at every traffic frame, so
// what does not move is worked out here.
struct InspectionDetail {
    let frame: InspectionFrame
    let building: BuildingReport?
    let title: String
    let summary: String?
    // In the order that `PeopleOrder` keeps.
    fileprivate(set) var people: [PersonRow] = []
    // The usual way to work, or the freight in its place.
    private(set) var dashes: CGPath
    // The freight behind a noise letter, once the letter is read from its pin.
    private(set) var freight: [Float] = []
    // The ends of that route, for VoiceOver.
    private(set) var marks: [MapMark] = []
    let route: CGPath
    // Where the people of the building work or live, each place once.
    let places: [CGPoint]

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
        summary = frame.building?.summary ?? parts.dropFirst().first.map(String.init)
        dashes = frame.usual.path(0, frame.usual.count / 2)
        route = frame.route.path(0, frame.route.count / 2)
        var places = [CGPoint]()
        for point in building?.people.compactMap(\.other) ?? [] where !places.contains(point) { places.append(point) }
        self.places = places
    }

    fileprivate mutating func showFreight() {
        guard frame.noiseRoute.count >= 4 else { return }
        freight = frame.noiseRoute
        dashes = freight.path(0, freight.count / 2)
        marks = [MapMark(label: "Start of the observed freight route", at: freight.point(0)),
                 MapMark(label: "End of the observed freight route", at: freight.point(freight.count - 2))]
    }

    fileprivate mutating func list(_ order: PeopleOrder) {
        guard let building, let notes = frame.building else { return }
        let people = Dictionary(building.people.map { ($0.id, $0) }) { first, _ in first }
        let words = Dictionary(notes.people.map { ($0.id, $0) }) { first, _ in first }
        self.people = order.ids.compactMap { id in
            guard let person = people[id], let notes = words[id] else { return nil }
            return PersonRow(person: person, notes: notes)
        }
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
    var following = false {
        didSet {
            guard following else { return }
            expanded = false
            routeOnly = false
        }
    }
    // Unfold the details, or fold them away.
    var expanded = false {
        didSet { if expanded { routeOnly = false } }
    }
    var people = false
    // The map shows the freight route that a noise letter is about, with the
    // letter folded away.
    private(set) var routeOnly = false
    // Where the map went to show that route. It fits the route again as the
    // card folds, until the player moves the map.
    var routeView: Camera?
    private var order = PeopleOrder()

    init() {}

    private init(request: UUID, back: BuildingReport?, order: PeopleOrder) {
        self.request = request
        self.back = back
        self.order = order
    }

    // Show the route behind a noise letter alone, or the letter again.
    mutating func toggleRoute() {
        guard detail?.freight.isEmpty == false else { return }
        routeView = nil
        if routeOnly {
            expanded = true
        } else {
            expanded = false
            following = false
            routeOnly = true
        }
    }

    mutating func begin(_ pick: InspectionRequest, back: BuildingReport?) -> UUID {
        let id = UUID()
        self = Inspector(request: id, back: back, order: order)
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
        if let building = result.building {
            order.show(result.frame.building?.people.map(\.id) ?? [], of: building.id)
            detail?.list(order)
        }
        if let letterWriter, result.frame.writer == letterWriter { detail?.showFreight() }
        // The letter comes back when its route is gone.
        if routeOnly && detail?.freight.isEmpty != false { expanded = true }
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
        followSelection()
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

extension Session {
    // What VoiceOver finds on the map. Both maps ask at every traffic frame, so
    // the lists are made before.
    var mapMarks: [MapMark] { (landSite == nil ? inspector.detail?.marks : land.mark?.marks) ?? [] }

    // The camera that brings what is inspected out from under the card at
    // `sheet`, on the flat map.
    func revealing(_ camera: Camera, above sheet: CGRect, center: CGPoint) -> Camera {
        if inspector.routeOnly { return showingRoute(camera, above: sheet, center: center) }
        // A letter is about its pin, wherever its writer is now.
        guard let detail = inspector.detail, let status,
              let point = pickedLetter?.pin ?? detail.building?.at ?? detail.position(in: status, blend: 1)
                ?? inspector.pickedPoint else { return camera }
        return camera.revealing(point, above: sheet, center: center)
    }

    func showingRoute(_ camera: Camera, above sheet: CGRect, center: CGPoint,
                      basis: CGAffineTransform = .identity) -> Camera {
        guard let route = inspector.detail?.freight, inspector.routeView ?? camera == camera else { return camera }
        return camera.showing(route, above: sheet, center: center, basis: basis)
    }
}

extension Camera {
    // The room that a card at `sheet` and the bars leave. A card in the right
    // half of the screen leaves the room beside it, and any other the room
    // above it.
    static func room(above sheet: CGRect, center: CGPoint) -> CGRect {
        let beside = sheet.minX > center.x
        let top: CGFloat = beside ? 90 : 140
        let right = (beside ? sheet.minX : 2 * center.x) - 40
        let bottom = (beside ? 2 * center.y - 90 : sheet.minY) - 40
        return CGRect(x: 40, y: top, width: max(60, right - 40), height: max(60, bottom - top))
    }

    // The camera that shows a whole route, x and y in turn, in that room.
    // `basis` turns the ground as the screen shows it.
    func showing(_ route: [Float], above sheet: CGRect, center: CGPoint, basis: CGAffineTransform) -> Camera {
        guard route.count >= 4 else { return self }
        let frame = stride(from: 0, to: route.count - 1, by: 2).reduce(CGRect.null) {
            $0.union(CGRect(origin: route.point($1).applying(basis), size: .zero))
        }
        let room = Self.room(above: sheet, center: center)
        let zoom = max(0.03, min(3, room.width / max(1, frame.width), room.height / max(1, frame.height)))
        let middle = CGPoint(x: frame.midX - (room.midX - center.x) / zoom,
                             y: frame.midY - (room.midY - center.y) / zoom).applying(basis.inverted())
        return Camera(x: middle.x, y: middle.y, zoom: zoom)
    }
}

enum InspectedRoadAction: Equatable {
    case addLane, removeLane, reshape, upgrade(RoadChoice), remove
}
