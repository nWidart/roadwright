import SwiftUI

// A building as the town shows it, for a card. The entrance faces down.
// Buildings of one kind differ in the light on their roofs, by their design.
struct FlatLotPicture: View {
    let model: Int
    var design: Int32 = 0

    var body: some View {
        let lot = FlatArt.shared.lots[model][0]
        // Leave a metre for the shadow and the end of the drive.
        let width = lot.width + 2, depth = lot.depth + 2
        Canvas { context, size in
            context.withCGContext { ctx in
                let scale = size.width / width
                ctx.scaleBy(x: scale, y: scale)
                ctx.translateBy(x: width / 2, y: depth / 2)
                let plot = Plot(design: design, x: 0, y: 0, facing: .pi / 2, width: Float(lot.width), depth: Float(lot.depth), model: UInt32(model))
                FlatPainter(ctx, zoom: scale, scale: abs(ctx.ctm.a)).paint(FlatScene.Lot(plot, art: .shared))
            }
        }
        .aspectRatio(width / depth, contentMode: .fit)
        .accessibilityHidden(true)
    }
}
