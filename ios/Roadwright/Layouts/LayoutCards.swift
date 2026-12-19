import SwiftUI

struct LayoutCards: View {
    static let tabs = [("Roundabouts", "arrow.triangle.2.circlepath"),
                       ("Interchanges", "road.lanes"),
                       ("Turn lanes", "arrow.turn.up.left")]
    @ObservedObject var session: Session
    let group: UInt32
    var atJunction = false
    @Environment(\.dismiss) private var dismiss

    static func hint(_ group: UInt32) -> String {
        switch group {
        case 0: "For a junction, a road or open ground"
        case 1: "Preview any layout · Drag to rotate"
        default: "Add left-turn lanes to a road or junction"
        }
    }

    static func columns(_ group: UInt32, _ height: UserInterfaceSizeClass?) -> [GridItem] {
        if height == .compact || group == 2 {
            let count = Session.layouts.filter { $0.group == group }.count
            return Array(repeating: GridItem(.flexible(), spacing: 9), count: count)
        }
        return [GridItem(.adaptive(minimum: group == 0 ? 98 : 80), spacing: 9)]
    }

    var body: some View {
        ForEach(Session.layouts.filter { $0.group == group }, id: \.index) { choice in
            let locked = choice.level > (session.status?.level ?? 1)
            let selected = session.layoutChoice?.index == choice.index
            Button {
                if atJunction {
                    session.previewJunction(choice)
                } else {
                    session.chooseLayout(choice, previewOnly: locked)
                    dismiss()
                }
            } label: {
                VStack(spacing: 0) {
                    LayoutIllustration(choice: choice)
                        .saturation(locked ? 0.2 : 1)
                        .frame(height: 96)
                        .overlay(alignment: .topTrailing) {
                            if locked {
                                Label("Level \(choice.level)", systemImage: "lock.fill")
                                    .font(.caption2.bold()).padding(5).background(paper, in: Capsule()).padding(4)
                            } else if selected {
                                Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.palette)
                                    .foregroundStyle(ink, sun).padding(5)
                            }
                        }
                    Text(choice.name).font(.subheadline.bold()).minimumScaleFactor(0.82)
                        .multilineTextAlignment(.center).padding(4)
                        .frame(maxWidth: .infinity, minHeight: 54)
                }
                .fixedSize(horizontal: false, vertical: true)
                .catalogueCard(selected)
            }
            .buttonStyle(CardPress())
            .disabled(locked && !choice.interchange)
            .accessibilityHint(locked && choice.interchange ? "Preview on the map without building" : "")
        }
    }
}

private struct LayoutIllustration: View {
    let choice: LayoutChoice

    var body: some View {
        Canvas { context, size in
            context.translateBy(x: size.width / 2, y: size.height / 2)
            if let turn = choice.turn {
                turnLanes(&context, size: size, crossroads: turn == 0)
            } else if choice.interchange {
                let zoom = min(size.width, size.height) / 490
                context.scaleBy(x: zoom, y: zoom)
                context.withCGContext { ctx in
                    LayoutMap.ramps(choice.illustration, in: ctx, zoom: zoom)
                }
            } else {
                let radius: CGFloat = choice.index == 0 ? 14 : choice.index == 1 ? 23 : 29
                let twoLanes = choice.index == 2
                var arms = Path()
                for sign: CGFloat in [-1, 1] {
                    arms.move(to: CGPoint(x: 0, y: sign * radius))
                    arms.addLine(to: CGPoint(x: 0, y: sign * size.height / 2))
                    arms.move(to: CGPoint(x: sign * radius, y: 0))
                    arms.addLine(to: CGPoint(x: sign * size.width / 2, y: 0))
                }
                let ring = Path(ellipseIn: CGRect.zero.insetBy(dx: -radius, dy: -radius))
                for outline in [true, false] {
                    let paint = GraphicsContext.Shading.color(outline ? ink : paper)
                    context.stroke(arms, with: paint, lineWidth: outline ? 14 : 10)
                    context.stroke(ring, with: paint, lineWidth: (twoLanes ? 12 : 7) + (outline ? 4 : 0))
                }
                context.stroke(arms, with: .color(ink.opacity(0.5)), lineWidth: 1)
                if twoLanes {
                    context.stroke(ring, with: .color(ink), style: StrokeStyle(lineWidth: 1, dash: [4, 4]))
                }
            }
        }
        .background(Color(red: 0.73, green: 0.88, blue: 0.54))
    }

    private func turnLanes(_ context: inout GraphicsContext, size: CGSize, crossroads: Bool) {
        let y: CGFloat = crossroads ? 0 : -14
        var roads = Path()
        roads.move(to: CGPoint(x: -size.width / 2, y: y))
        roads.addLine(to: CGPoint(x: size.width / 2, y: y))
        roads.move(to: CGPoint(x: 0, y: crossroads ? -size.height / 2 : y))
        roads.addLine(to: CGPoint(x: 0, y: size.height / 2))
        context.stroke(roads, with: .color(ink), lineWidth: 29)
        context.stroke(roads, with: .color(paper), lineWidth: 25)
        context.draw(Image(systemName: "arrow.turn.up.left"), in: CGRect(x: -10, y: y - 6, width: 15, height: 40))
    }
}
