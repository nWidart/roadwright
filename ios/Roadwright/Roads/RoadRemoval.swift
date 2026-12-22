import SwiftUI

extension RoadRemoval {
    var summary: String {
        var length: CGFloat = 0
        for index in stride(from: 2, to: line.count, by: 2) {
            let a = line.point(index - 2)
            let b = line.point(index)
            length += hypot(b.x - a.x, b.y - a.y)
        }
        let price = refund == 0 ? "No refund" : "\(dollars(Int(refund), signed: false)) refund" + upkeepNote(upkeep)
        let question = auxiliaryLane ? "Remove ramp and auxiliary lane? · \(price)" : "Remove \(Int(length.rounded())) m of road? · \(price)"
        guard lostAccess > 0 else { return question }
        let plots = lostAccess == 1 ? "1 building" : "\(lostAccess) buildings"
        return "\(question)\n\(plots) will lose road access"
    }

    func draw(in ctx: CGContext, zoom: CGFloat) {
        let path = line.path(0, line.count / 2)
        let size = max(CGFloat(width), 5 / zoom)
        ctx.setLineCap(.butt)
        ctx.setStrokeColor(UIColor.white.cgColor)
        ctx.setLineWidth(size + 4 / zoom)
        ctx.addPath(path)
        ctx.strokePath()
        ctx.setStrokeColor(UIColor(red: 0.82, green: 0.19, blue: 0.16, alpha: 0.92).cgColor)
        ctx.setLineWidth(size)
        ctx.addPath(path)
        ctx.strokePath()
    }
}
