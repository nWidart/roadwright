import CoreGraphics
import Foundation

extension MapLayer {
    var reading: ReadingLayer {
        switch self {
        case .congestion: .congestion
        case .flow: .traffic
        case .usage: .usage
        case .logistics: .logistics
        case .demand, .live: .demand
        case .access: .access
        case .noise: .noise
        case .air: .air
        case .mood: .mood
        }
    }

    var field: FieldMode? { self == .noise ? .noise : self == .air ? .air : nil }
}

// What the map tells beside the open layer: where drivers lose time, how they
// took to new roads, the noise and the air, and what is under a still finger.
// Both maps draw it. Rust is read beside the queue of edits and never while
// drawing, so a slow answer only shows a little later.
@MainActor
final class MapStudy: ObservableObject {
    struct Field {
        let mode: FieldMode
        let proposal: FieldProposal?
        let ground: FieldGround
        let image: CGImage
        let revision: UInt64
        fileprivate(set) var stamp: Stamp
    }

    // The town at one second of its clock. An edit makes a new map.
    struct Stamp: Equatable {
        let map: ObjectIdentifier
        let second: UInt64
    }

    // The map that shows this. It looks again when something changed.
    var changed: () -> Void = {}
    // Goes up with each change that the signs layer draws.
    private(set) var version = 0
    private(set) var rings: [LostTimeRing] = []
    private(set) var notes: RoadNotes?
    private(set) var field: Field?
    // Only while the finger is down.
    @Published private(set) var reading: MapReading?
    // The key of the layer leaves its place to a reading that fits nowhere else.
    @Published private(set) var coversKey = false
    // What the key says about the colours of the field.
    @Published private(set) var hint = ""
    // Towns with the old rules colour the plots and have no field.
    private(set) var hasField = false

    private var stamp: Stamp?
    private var readAt = ContinuousClock.now
    private var busy = false
    private var painting = false
    private(set) var hold = MapHold()
    private var watch: Task<Void, Never>?

    // Both maps call this whenever they refresh. `view` is the ground in sight.
    func look(_ session: Session, view: CGRect) {
        guard let map = session.map, !session.loading else {
            if session.loading { clear() }
            return
        }
        let now = Stamp(map: ObjectIdentifier(map), second: (session.status?.tick ?? 0) / 10)
        // At the highest speed a second of the town is an eighth of a second.
        let due = stamp?.map != now.map || !session.playing || .now - readAt > .milliseconds(400)
        if now != stamp, due, !busy { read(session, at: now) }
        if let stamp { paint(session, view: view, at: stamp) }
    }

    private func clear() {
        release()
        stamp = nil
        rings = []
        notes = nil
        field = nil
        hasField = false
    }

    private func read(_ session: Session, at now: Stamp) {
        stamp = now
        readAt = .now
        busy = true
        Task {
            let next = await session.study { ($0.lostTimeRings(), $0.roadNotes(), $0.generatedPlay()) }
            busy = false
            guard let next, stamp?.map == now.map else { return changed() }
            let differs = rings != next.0 || notes != next.1 || hasField != next.2
            (rings, notes, hasField) = next
            if differs { version += 1 }
            // An edit may have come while this was read.
            if differs || session.map.map(ObjectIdentifier.init) != now.map { changed() }
        }
    }

    private func wish(_ session: Session) -> (mode: FieldMode, proposal: FieldProposal?)? {
        guard hasField else { return nil }
        let mode = session.overlay?.layer.field
        if let plot = session.site?.plot {
            let from = session.buildingTool == .move ? session.selection.map { FieldPlace(x: $0.plot.x, y: $0.plot.y) } : nil
            return (mode ?? .both, FieldProposal(x: plot.x, y: plot.y, model: plot.model, from: from))
        }
        // One group alone shows its plots instead.
        guard let mode, session.overlay?.filter == nil else { return nil }
        return (mode, nil)
    }

    private func paint(_ session: Session, view: CGRect, at now: Stamp) {
        guard let (mode, proposal) = wish(session) else {
            if field != nil { field = nil; version += 1 }
            return
        }
        guard !painting, !view.isEmpty else { return }
        let left = Float(view.minX), top = Float(view.minY), right = Float(view.maxX), bottom = Float(view.maxY)
        let same = field?.mode == mode && field?.proposal == proposal
            && field.map { fieldCovers(ground: $0.ground, left: left, top: top, right: right, bottom: bottom) } == true
        if same && field?.stamp == now { return }
        let revision = same ? field?.revision : nil
        painting = true
        Task {
            let picture: FieldPicture?? = await session.study { game in
                if let revision, game.environmentRevision(mode: mode) == revision { return nil }
                return game.environmentField(left: left, top: top, right: right, bottom: bottom, mode: mode, proposal: proposal)
            }
            painting = false
            if let picture = picture.flatMap({ $0 }) {
                if hint != picture.hint, !picture.hint.isEmpty { hint = picture.hint }
                field = MapStudy.image(picture).map {
                    Field(mode: mode, proposal: proposal, ground: picture.ground, image: $0, revision: picture.revision, stamp: now)
                }
                version += 1
            } else {
                field?.stamp = now
                // The finger may have moved on in the meantime.
                guard !same else { return }
            }
            changed()
        }
    }

    private static func image(_ picture: FieldPicture) -> CGImage? {
        let side = Int(picture.pixels)
        guard let data = CGDataProvider(data: picture.rgba as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB)
        else { return nil }
        return CGImage(width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: side * 4, space: space,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: data,
                       decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    }
}

// The reading under a finger that rests.
extension MapStudy {
    // `ground` says what the finger points at and how many points a metre has.
    // It gives nothing over a letter or a bus, or while the map moves by itself.
    func press(_ point: CGPoint, fingers: Int, in session: Session, ground: @escaping () -> (CGPoint, CGFloat)?) {
        release()
        hold.down(point, fingers: fingers)
        guard hold.point != nil else { return }
        watch = Task {
            var wait = MapHold.delay
            while true {
                do { try await Task.sleep(for: wait) } catch { return }
                guard let (place, zoom) = ground() else { return hide() }
                let layer = session.overlay?.layer.reading ?? .none
                let next = await session.study { MapStudy.read($0, at: place, zoom: zoom, layer: layer) }
                guard !Task.isCancelled else { return }
                guard let next = next.flatMap({ $0 }) else { return hide() }
                hold.show()
                if reading != next {
                    reading = next
                    changed()
                }
                wait = MapHold.again
            }
        }
    }

    // First exactly at the point. A finger is wider than a pointer, so when
    // nothing is there, look as far around it as a finger covers.
    nonisolated static func read(_ game: Game, at point: CGPoint, zoom: CGFloat, layer: ReadingLayer) -> MapReading? {
        func look(_ zoom: CGFloat) -> MapReading? {
            game.mapReading(x: Float(point.x), y: Float(point.y), zoom: Float(zoom), layer: layer)
        }
        return look(zoom) ?? look(zoom * 0.4)
    }

    func drag(to point: CGPoint) {
        if hold.point != nil, !hold.rests(at: point) { release() }
    }

    // Whether the finger got a reading, so that its lift is no tap.
    @discardableResult
    func release() -> Bool {
        let shown = hold.shown
        hold.end()
        hide()
        return shown
    }

    func cover(key: Bool) {
        if coversKey != key { coversKey = key }
    }

    // The map moves by itself, so the finger no longer points at the same thing.
    func lose() {
        hold.lose()
        hide()
    }

    private func hide() {
        watch?.cancel()
        watch = nil
        cover(key: false)
        if reading != nil {
            reading = nil
            changed()
        }
    }
}

extension Status {
    // A bus tells its own story with a tap.
    func bus(near point: CGPoint, zoom: CGFloat) -> Bool {
        let reach = max(6, 12 / zoom)
        return zip(targets.indices, targets).contains { row, target in
            guard case .bus = target, row * VehiclePose.stride < positions.count else { return false }
            let place = VehiclePose(positions: positions, motion: motion, at: row * VehiclePose.stride, blend: 1).point
            return hypot(place.x - point.x, place.y - point.y) < reach
        }
    }
}
