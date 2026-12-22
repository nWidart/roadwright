import CoreGraphics
import CoreText
import Foundation

extension Camera {
    // From map metres to points on a screen with its middle at `center`.
    func ground(center: CGPoint) -> CGAffineTransform {
        CGAffineTransform(a: zoom, b: 0, c: 0, d: zoom, tx: center.x - x * zoom, ty: center.y - y * zoom)
    }
}

extension MapStudy {
    // The field lies on the ground, so a bridge hides it.
    func drawField(in ctx: CGContext, decks: [FlatScene.Deck] = []) {
        guard let field else { return }
        let side = CGFloat(field.ground.side)
        ctx.drawLevels([0], under: decks) { _ in
            ctx.saveGState()
            defer { ctx.restoreGState() }
            // The first row of the picture is the top of the ground.
            ctx.translateBy(x: CGFloat(field.ground.left), y: CGFloat(field.ground.top) + side)
            ctx.scaleBy(x: 1, y: -1)
            ctx.interpolationQuality = .medium
            ctx.draw(field.image, in: CGRect(x: 0, y: 0, width: side, height: side))
        }
    }
}

// One line of words on the map, in points with y pointing down.
struct MapWords {
    let line: CTLine
    let size: CGSize
    private let descent: CGFloat

    init(_ text: String, size: CGFloat, colour: CGColor, edge: CGColor? = nil, width: CGFloat = 0) {
        let font = CTFontCreateUIFontForLanguage(.emphasizedSystem, size, nil)!
        var style: [CFString: Any] = [kCTFontAttributeName: font, kCTForegroundColorAttributeName: colour]
        if let edge {
            // A negative width, in percent of the size, fills the letters too.
            style[kCTStrokeColorAttributeName] = edge
            style[kCTStrokeWidthAttributeName] = -100 * width / size
        }
        line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, style as CFDictionary))
        var ascent: CGFloat = 0, descent: CGFloat = 0
        let width = CTLineGetTypographicBounds(line, &ascent, &descent, nil)
        self.size = CGSize(width: width, height: ascent + descent)
        self.descent = descent
    }

    func draw(in ctx: CGContext, middle: CGPoint) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineJoin(.round)
        ctx.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        ctx.textPosition = CGPoint(x: middle.x - size.width / 2, y: middle.y + size.height / 2 - descent)
        CTLineDraw(line, ctx)
    }
}

// The names on the links of a picked building.
enum LinkNames {
    // Keep neighbours apart, even along a row of shops, and leave out a name
    // that finds no room. A name that is off the screen takes none.
    static func places(_ middles: [CGPoint?]) -> [CGPoint?] {
        var taken: [CGPoint] = []
        return middles.map { middle in
            guard let middle else { return nil }
            for shift in [0, -19, 38, -38, 57] as [CGFloat] {
                let place = CGPoint(x: middle.x, y: middle.y + shift)
                guard taken.allSatisfy({ abs(place.x - $0.x) > 180 || abs(place.y - $0.y) > 17 }) else { continue }
                taken.append(place)
                return place
            }
            return nil
        }
    }
}

extension TrafficOverlay {
    // The context is in points. The names go over the middle of their links.
    func drawNames(in ctx: CGContext, view: CGRect, ground: CGAffineTransform) {
        guard let freight, freight.focused, freight.links.contains(where: { !$0.caption.isEmpty }) else { return }
        let white = CGColor(gray: 1, alpha: 1)
        let words = freight.links.map { MapWords($0.caption, size: 12, colour: white) }
        let middles = freight.links.indices.map { i -> CGPoint? in
            let place = freight.links[i].middle.applying(ground)
            guard visible(i), !freight.links[i].caption.isEmpty, view.contains(place) else { return nil }
            // Keep the whole name on a narrow screen.
            let half = words[i].size.width / 2 + 6
            return CGPoint(x: max(view.minX + half, min(place.x, view.maxX - half)), y: place.y)
        }
        for (i, place) in LinkNames.places(middles).enumerated() {
            guard let place else { continue }
            // The edge first, so that it never eats a letter.
            let at = CGPoint(x: place.x, y: place.y - 14)
            MapWords(freight.links[i].caption, size: 12, colour: FlatArt.shared.ink, edge: FlatArt.shared.ink, width: 3).draw(in: ctx, middle: at)
            words[i].draw(in: ctx, middle: at)
        }
    }
}
