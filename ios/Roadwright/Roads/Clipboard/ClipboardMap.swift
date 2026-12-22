import UIKit

extension ClipboardTool {
    func draw(in ctx: CGContext, zoom: CGFloat, arrow: @escaping (RoadArrow) -> Void,
              building: (Plot, UIColor) -> Void) {
        let color = pasting ? paint(preview?.allowed == true ? 0x44dbad : 0xf24b44) : paint(0x56b9ff)
        let ink = paint(0x2b3350)
        if let box = selection {
            ctx.setFillColor(color.withAlphaComponent(0.16).cgColor)
            ctx.fill(box)
            ctx.setStrokeColor(ink.cgColor)
            ctx.stroke(box, width: 4 / zoom)
            ctx.setStrokeColor(UIColor.white.cgColor)
            ctx.stroke(box, width: 2 / zoom)
        }
        if let preview {
            // A paste shows its finished roads already.
            if preview.finished == nil { LayoutMap.ramps(preview.roads, in: ctx, zoom: zoom, color: color, arrow: arrow) }
            ctx.setStrokeColor(ink.cgColor)
            for plot in preview.plots { building(plot, color) }
        }
        if let first {
            ctx.setStrokeColor(ink.cgColor)
            ctx.setLineWidth(2 / zoom)
            ctx.setFillColor(paint(0xffda4f).cgColor)
            ctx.addEllipse(in: CGRect(origin: first, size: .zero).insetBy(dx: -6 / zoom, dy: -6 / zoom))
            ctx.drawPath(using: .fillStroke)
        }
    }
}
