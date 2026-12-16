import CoreGraphics
import Foundation

extension Check {
    // Compare a busy morning with the browser, including an active bus line.
    static func checkSurvey(input: String, output: String) throws {
        let data = try Data(contentsOf: URL(fileURLWithPath: input + ".bus"))
        let game = try Town(id: UUID(), data: data).game
        _ = game.advance(steps: 2000)
        let before = game.save()
        let map = MapPaths(game.map())
        var result: [String: Any] = [:]
        for layer in [MapLayer.access, .noise, .air, .mood, .demand, .live, .logistics] {
            var overlay = TrafficOverlay(game: game, layer: layer, map: map, previous: nil, filter: nil, size: 100)
            if let survey = overlay.survey {
                result[String(describing: layer)] = [survey.counts, survey.corridors.map(\.count)]
            } else {
                result[String(describing: layer)] = overlay.groups
            }
            guard let band = overlay.counts.lastIndex(where: { $0 > 0 }) else { continue }
            overlay = TrafficOverlay(game: game, layer: layer, map: map, previous: overlay, filter: band, size: 100)
            for size in [CGSize(width: 350, height: 600), CGSize(width: 600, height: 180)] {
                let focus = overlay.findNext(in: size, zoom: 1)!
                precondition(overlay.groups[overlay.selected!] == band)
                let w = Int(size.width), h = Int(size.height)
                let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
                ctx.translateBy(x: size.width / 2, y: size.height / 2)
                ctx.scaleBy(x: focus.zoom, y: focus.zoom)
                ctx.translateBy(x: -focus.x, y: -focus.y)
                overlay.draw(in: ctx, zoom: focus.zoom)
                let pixels = UnsafeRawBufferPointer(start: ctx.data, count: w * h * 4)
                precondition(pixels.contains { $0 != 0 })
                if let survey = overlay.survey {
                    for marker in survey.corridors[overlay.selected!].members.values {
                        precondition(ctx.boundingBoxOfClipPath.contains(marker.at))
                    }
                }
            }
        }
        let history = game.statistics()
        result["history"] = history.map { s -> [Any] in
            [s.clock, s.trips as Any, s.queues, s.money, s.happiness as Any, s.people, s.vehicles]
        }
        for hours in [6, 12, 24] {
            let window = ReadingWindow(history, hours: hours, selection: nil)
            precondition(window.samples.count == min(history.count, 2 * hours + 1))
            precondition(window.index == window.last && window.fraction == 1)
            precondition(window.nearest(-1) == 0 && window.nearest(2) == window.last)
            precondition(window.nearest(0.5) == window.last / 2)
        }
        precondition(game.save() == before)
        try JSONSerialization.data(withJSONObject: result).write(to: URL(fileURLWithPath: output + ".survey"))
    }
}
