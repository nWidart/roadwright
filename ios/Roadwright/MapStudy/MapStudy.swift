import CoreGraphics
import Foundation

extension MapLayer {
    var field: FieldMode? { self == .noise ? .noise : self == .air ? .air : nil }
}

// What the map tells beside the open layer: where drivers lose time, how they
// took to new roads, and the noise and the air.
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
    // What the key says about the colours of the field.
    @Published private(set) var hint = ""
    // Towns with the old rules colour the plots and have no field.
    private(set) var hasField = false

    private var stamp: Stamp?
    private var readAt = ContinuousClock.now
    private var busy = false
    private var painting = false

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
