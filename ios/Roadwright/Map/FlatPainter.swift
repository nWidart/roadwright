import CoreGraphics
import Foundation

// Lays the flat map in the order that the web does. It needs no UIKit, so
// tiles paint on any thread and the host checks can paint too.
struct FlatPainter {
    let art: FlatArt
    let ctx: CGContext
    // Points for each metre, which sets how strong the fine detail is, and
    // pixels for each metre, which tells what is too small to see.
    let zoom, scale: CGFloat

    init(_ ctx: CGContext, zoom: CGFloat, scale: CGFloat, art: FlatArt = .shared) {
        self.ctx = ctx
        self.zoom = zoom
        self.scale = scale
        self.art = art
    }

    func paint(_ scene: FlatScene, in area: CGRect) {
        let view = FlatScene.box(area)
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineJoin(.round)
        grass(in: area)
        for coat in scene.country { lay(coat, view, area) }
        // The verge is a couple of metres wide.
        if scale > 0.7 { for coat in scene.roadside { lay(coat, view, area) } }
        for lot in scene.lots.visible(view) { paint(lot) }
        roads(scene, view, area)
        trees(scene.trees.visible(view))
        for deck in scene.decks { paint(deck, view, area) }
        shelters(scene.shelterPlaces.visible(view))
        shade(scene, area)
    }

    func grass(in area: CGRect) {
        let grass = art.grounds["grass"]!
        ctx.setFillColor(grass.colour!)
        ctx.fill(area)
        lay(grass, in: area)
    }

    // Locked land, out to the edge of the grass.
    private func shade(_ scene: FlatScene, _ area: CGRect) {
        guard scene.locked else { return }
        let land = CGMutablePath()
        land.addRect(area)
        for tile in scene.unlocked {
            let part = tile.intersection(area)
            if !part.isEmpty { land.addRect(part) }
        }
        ctx.setFillColor(art.ink.copy(alpha: 0.34)!)
        ctx.addPath(land)
        ctx.fillPath(using: .evenOdd)
    }

    // MARK: Ground

    private func lay(_ ground: FlatArt.Ground, in area: CGRect, alpha: CGFloat = 1, angle: CGFloat = 0) {
        for layer in ground.layers {
            let strength = layer.alpha(at: zoom) * alpha
            guard strength > 0.004 else { continue }
            ctx.saveGState()
            ctx.setAlpha(strength)
            ctx.interpolationQuality = .low
            ctx.clip(to: area)
            ctx.rotate(by: angle)
            // The first row of a picture lies at the top, where y is least.
            ctx.scaleBy(x: 1, y: -1)
            let side = layer.metres
            ctx.draw(scale <= 1 ? layer.far : layer.near, in: CGRect(x: 0, y: -side, width: side, height: side), byTiling: true)
            ctx.restoreGState()
        }
    }

    private func lay(_ coat: FlatScene.Coat, _ view: FlatScene.Box, _ area: CGRect) {
        lay(coat, coat.shapes.visible(view), area)
    }

    private func lay(_ coat: FlatScene.Coat, _ ranges: [Range<Int>], _ area: CGRect = .null) {
        guard !ranges.isEmpty else { return }
        let style = coat.coat, floats = coat.floats
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setAlpha(style.alpha)
        if style.kind == .triangles {
            ctx.setLineWidth(max(0.4, 0.8 / scale))
            for range in ranges {
                let i = range.lowerBound
                let colour = FlatArt.colour(Int(floats[i]))
                ctx.setFillColor(colour)
                ctx.setStrokeColor(colour)
                ctx.addLines(between: [floats.point(i + 1), floats.point(i + 3), floats.point(i + 5)])
                ctx.closePath()
                ctx.drawPath(using: .fillStroke)
            }
            return
        }
        // One path for all, so that no overlap is darker.
        let path = CGMutablePath()
        for range in ranges {
            let i = range.lowerBound
            if style.kind == .dots {
                let r = CGFloat(floats[i + 2]), p = floats.point(i)
                path.addEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r))
            } else if style.kind == .line, !style.roundEnds {
                path.addPath(floats.lapped((i + 1)..<range.upperBound))
            } else {
                for k in stride(from: i + 1, to: range.upperBound, by: 2) {
                    if k == i + 1 { path.move(to: floats.point(k)) } else { path.addLine(to: floats.point(k)) }
                }
                if style.kind == .fill { path.closeSubpath() }
            }
        }
        let line = style.kind == .line
        if line {
            ctx.setLineWidth(style.width)
            ctx.setLineCap(style.roundEnds ? .round : .butt)
        }
        if let colour = style.colour {
            ctx.addPath(path)
            if line {
                ctx.setStrokeColor(colour)
                ctx.strokePath()
            } else {
                ctx.setFillColor(colour)
                ctx.fillPath()
            }
        }
        if let texture = style.texture, let ground = art.grounds[texture] {
            ctx.addPath(path)
            if line { ctx.replacePathWithStrokedPath() }
            ctx.clip()
            lay(ground, in: area, alpha: style.alpha, angle: style.angle)
        }
    }

    // MARK: Lots

    // The front faces the road. The picker, the placement and the finished lot
    // all use this.
    func paint(_ lot: FlatScene.Lot) {
        ctx.saveGState()
        ctx.concatenate(lot.place)
        let least = 0.5 / scale
        for fill in lot.look.fills where fill.size > least {
            let step: Int
            switch fill.light {
            case .none: step = 0
            case .front: step = Int(lot.light.front)
            case .side: step = Int(lot.light.side)
            }
            ctx.setFillColor(fill.colours[min(step, fill.colours.count - 1)])
            if let fall = fill.fall {
                // A shadow falls the same way however the building stands.
                let c = cos(-lot.facing), s = sin(-lot.facing)
                ctx.saveGState()
                ctx.translateBy(x: fall.x * c - fall.y * s, y: fall.x * s + fall.y * c)
                ctx.addPath(fill.path)
                ctx.fillPath()
                ctx.restoreGState()
            } else {
                ctx.addPath(fill.path)
                ctx.fillPath()
            }
        }
        ctx.restoreGState()
    }

    // MARK: Roads

    private func roads(_ scene: FlatScene, _ view: FlatScene.Box, _ area: CGRect) {
        let layers = scene.layers.map { ($0.strips.visible(view), $0.patches.visible(view)) }
        let strips = layers.flatMap(\.0), patches = layers.flatMap(\.1)
        guard !strips.isEmpty || !patches.isEmpty else { return }
        ctx.setLineCap(.butt)
        let far = art.farKerb.alpha(at: zoom)
        if far > 0 { outline(strips, patches, by: art.farKerb.width, art.ink.copy(alpha: far)!) }
        outline(strips, patches, by: art.kerb, art.ink)

        let wear = art.grounds["asphalt"]!
        let worn = wear.layers.contains { $0.alpha(at: zoom) > 0.004 }
        // Wear shows only on the surfaces that are already in this layer.
        if worn { ctx.beginTransparencyLayer(in: area, auxiliaryInfo: nil) }
        for (strips, patches) in layers {
            for strip in strips { paint(strip) }
            for patch in patches { paint(patch) }
        }
        if worn {
            ctx.saveGState()
            ctx.setBlendMode(.sourceAtop)
            lay(wear, in: area)
            ctx.restoreGState()
            ctx.endTransparencyLayer()
        }
        lines(scene.lines.visible(view))
        if scale > 0.8 { arrows(scene.arrows.visible(view)) }
    }

    private func outline(_ strips: [FlatScene.Strip], _ patches: [FlatScene.Patch], by edge: CGFloat, _ colour: CGColor) {
        ctx.setStrokeColor(colour)
        ctx.setFillColor(colour)
        for (width, same) in Dictionary(grouping: strips, by: \.width) {
            ctx.setLineWidth(width + 2 * edge)
            for strip in same { ctx.addPath(strip.path) }
            ctx.strokePath()
        }
        ctx.setLineWidth(2 * edge)
        for patch in patches {
            ctx.addPath(patch.path)
            ctx.drawPath(using: .fillStroke)
            let r = patch.radius + edge
            ctx.fillEllipse(in: CGRect(x: patch.middle.x - r, y: patch.middle.y - r, width: 2 * r, height: 2 * r))
        }
    }

    private func paint(_ strip: FlatScene.Strip) {
        surface(strip.path, width: strip.width, start: strip.start, end: strip.end, from: strip.from, to: strip.to)
    }

    private func paint(_ patch: FlatScene.Patch) {
        ctx.setFillColor(patch.colour)
        if !patch.empty { ctx.addPath(patch.path); ctx.fillPath() }
        if patch.radius > 0 {
            let r = patch.radius
            ctx.fillEllipse(in: CGRect(x: patch.middle.x - r, y: patch.middle.y - r, width: 2 * r, height: 2 * r))
        }
    }

    private func surface(_ path: CGPath, width: CGFloat, start: CGColor, end: CGColor, from: CGPoint, to: CGPoint) {
        ctx.setLineWidth(width)
        ctx.addPath(path)
        guard start != end, let blend = CGGradient(colorsSpace: nil, colors: [start, end] as CFArray, locations: nil) else {
            ctx.setStrokeColor(start)
            ctx.strokePath()
            return
        }
        ctx.saveGState()
        ctx.replacePathWithStrokedPath()
        ctx.clip()
        ctx.drawLinearGradient(blend, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        ctx.restoreGState()
    }

    // One road with its kerbs, as it looks once built. Previews of a finished
    // road call this for each road of their plan. Speeds are in metres per
    // second. It paints roads on the ground: those on a deck have edges,
    // pillars and a shadow, which come from Rust.
    func road(_ line: [Float], width: CGFloat, speed: Float, endSpeed: Float? = nil, kerbs: Bool = true) {
        guard line.count >= 4 else { return }
        let path = line[...].linePath
        ctx.saveGState()
        ctx.setLineJoin(.round)
        ctx.setLineCap(.butt)
        if kerbs {
            ctx.setStrokeColor(art.ink)
            ctx.setLineWidth(width + 2 * art.kerb)
            ctx.addPath(path)
            ctx.strokePath()
        }
        surface(path, width: width, start: art.surface(speed).colour, end: art.surface(endSpeed ?? speed).colour,
                from: line[...].first2, to: line[...].last2)
        ctx.restoreGState()
    }

    // The weight, dash and shade of each kind of line. The art lists them in
    // the order to paint them.
    func lines(_ lines: [FlatScene.Line]) {
        guard !lines.isEmpty else { return }
        let groups = Dictionary(grouping: lines) { 2 * $0.kind + ($0.light ? 1 : 0) }
        ctx.saveGState()
        for marking in art.markings where marking.width * scale > 0.35 {
            guard let group = groups[2 * marking.kind + (marking.light ? 1 : 0)] else { continue }
            ctx.setStrokeColor(marking.colour)
            ctx.setLineWidth(marking.width)
            ctx.setLineCap(marking.cap)
            ctx.setLineJoin(marking.join)
            ctx.setLineDash(phase: marking.phase, lengths: marking.dash)
            for line in group {
                ctx.addPath(line.path)
                // A dash starts again with each line. Whole lines go down as
                // one, no darker where two of them meet.
                if !marking.dash.isEmpty { ctx.strokePath() }
            }
            ctx.strokePath()
        }
        ctx.restoreGState()
    }

    func arrows(_ arrows: [FlatScene.Arrow]) {
        for light in [false, true] {
            let same = arrows.filter { $0.light == light }
            guard !same.isEmpty else { continue }
            ctx.setFillColor(light ? art.paper.copy(alpha: 0.94)! : art.ink.copy(alpha: 0.57)!)
            for arrow in same { ctx.addPath(arrow.path) }
            ctx.fillPath()
        }
    }

    // The arrows on every lane of a highway, or of all of them. A deck hides
    // those of the roads below it.
    func directions(_ scene: FlatScene, of road: UInt32? = nil) {
        let view = FlatScene.box(ctx.boundingBoxOfClipPath)
        var levels = Array(repeating: [FlatScene.Arrow](), count: 3)
        for entry in scene.directions where road == nil || entry.road == road {
            levels[min(2, entry.level)] += entry.arrows.visible(view)
        }
        ctx.drawLevels(levels.indices.filter { !levels[$0].isEmpty }, under: scene.decks) { arrows(levels[$0]) }
    }

    // The shadow and the pillars of a deck fall on the vehicles below it.
    // `places` are where those stand, in a picture with nothing else. Each
    // frame does this, so take only what meets one of them.
    func shade(by deck: FlatScene.Deck, on places: [FlatScene.Box]) {
        ctx.saveGState()
        ctx.setBlendMode(.sourceAtop)
        let shadows = deck.shadow.touching(places)
        // One path with shapes all over the screen takes many times as long.
        clip(to: shadows.places) { for shadow in shadows.items { lay([shadow], deck.shadowColour) } }
        for coat in deck.pillars {
            let legs = coat.shapes.touching(places)
            clip(to: legs.places) { for leg in legs.items { lay(coat, [leg]) } }
        }
        ctx.restoreGState()
    }

    // Clears the place of a deck, to show it in the picture below. Only the
    // `places` have something there.
    func wipe(_ deck: FlatScene.Deck, on places: [FlatScene.Box]) {
        let covers = deck.cover.touching(places)
        clip(to: covers.places) { ctx.wipe(covers.items) }
    }

    // Whole pixels, which cost much less to clip to.
    private func clip(to places: [FlatScene.Box], _ draw: () -> Void) {
        guard !places.isEmpty else { return }
        ctx.saveGState()
        ctx.clip(to: places.map { ctx.convertToUserSpace(ctx.convertToDeviceSpace(FlatScene.rect($0)).integral) })
        draw()
        ctx.restoreGState()
    }

    private func lay(_ shadows: [CGPath], _ colour: CGColor) {
        guard !shadows.isEmpty else { return }
        ctx.setFillColor(colour)
        for path in shadows { ctx.addPath(path) }
        ctx.fillPath()
    }

    private func paint(_ deck: FlatScene.Deck, _ view: FlatScene.Box, _ area: CGRect) {
        let strips = deck.surfaces.visible(view)
        ctx.saveGState()
        defer { ctx.restoreGState() }
        lay(deck.shadow.visible(view), deck.shadowColour)
        for coat in deck.coats { lay(coat, view, area) }
        ctx.setLineCap(.butt)
        for strip in strips { paint(strip) }
        for coat in deck.joins { lay(coat, view, area) }
        lines(deck.lines.visible(view))
        if scale > 0.8 { arrows(deck.arrows.visible(view)) }
    }

    // MARK: Trees and shelters

    // One coat over every tree before the next, so that no shadow falls on a
    // neighbour's crown.
    private func trees(_ trees: [FlatScene.Tree]) {
        guard !trees.isEmpty else { return }
        let most = art.trees.map(\.count).max() ?? 0
        for i in 0..<most {
            for (kind, coats) in art.trees.enumerated() where i < coats.count {
                let coat = coats[i]
                var any = false
                for tree in trees where tree.kind == kind && coat.size * tree.radius * scale > 0.7 {
                    let r = tree.radius
                    var place = CGAffineTransform(translationX: tree.at.x + coat.offset.x * r, y: tree.at.y + coat.offset.y * r)
                        .scaledBy(x: r, y: r)
                    if coat.turns { place = place.rotated(by: tree.turn) }
                    ctx.addPath(coat.path.copy(using: &place)!)
                    any = true
                }
                guard any, let fill = coat.fill else { continue }
                ctx.setFillColor(fill)
                ctx.fillPath()
            }
        }
    }

    // A bench stays readable at neighbourhood scale without covering traffic.
    func shelterPlace(_ place: CGAffineTransform) -> CGAffineTransform? {
        guard zoom >= art.shelter.shownFrom else { return nil }
        let size = max(1, art.shelter.leastWidth / (8.6 * zoom))
        return place.scaledBy(x: size, y: size)
    }

    private func shelters(_ places: [CGAffineTransform]) {
        for place in places {
            guard let place = shelterPlace(place) else { return }
            paint(art.shelter.coats, at: place)
        }
    }

    func paint(_ coats: [FlatArt.Coat], at place: CGAffineTransform) {
        ctx.saveGState()
        ctx.concatenate(place)
        for coat in coats {
            ctx.addPath(coat.path)
            if let fill = coat.fill {
                ctx.setFillColor(fill)
                ctx.fillPath()
            } else if let stroke = coat.stroke {
                ctx.setStrokeColor(stroke)
                ctx.setLineWidth(coat.width)
                ctx.strokePath()
            }
        }
        ctx.restoreGState()
    }
}

extension CGContext {
    // Draws what lies on the roads at some levels, from the ground up, over a
    // picture that has the decks. Each deck hides what is under it.
    func drawLevels(_ levels: [Int], under decks: [FlatScene.Deck], _ draw: (Int) -> Void) {
        guard let lowest = levels.first else { return }
        let view = FlatScene.box(boundingBoxOfClipPath)
        let covers = decks.filter { $0.level > lowest }.map { ($0.level, $0.cover.visible(view)) }.filter { !$0.1.isEmpty }
        if !covers.isEmpty { beginTransparencyLayer(auxiliaryInfo: nil) }
        for level in Set(levels + covers.map(\.0)).sorted() {
            for (above, cover) in covers where above == level { wipe(cover) }
            if levels.contains(level) { draw(level) }
        }
        if !covers.isEmpty { endTransparencyLayer() }
    }

    // Takes away what this picture has at the place of a deck, to show the
    // deck in the picture below.
    func wipe(_ covers: [FlatScene.Cover]) {
        guard !covers.isEmpty else { return }
        saveGState()
        setBlendMode(.clear)
        setLineJoin(.round)
        setLineCap(.butt)
        for cover in covers {
            setLineWidth(cover.width)
            addPath(cover.path)
            drawPath(using: cover.filled ? .fillStroke : .stroke)
        }
        restoreGState()
    }
}
