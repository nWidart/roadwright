import SwiftUI

struct JunctionIcon: View {
    var body: some View {
        Canvas { context, size in
            let r = size.width / 2
            var cross = Path()
            cross.move(to: CGPoint(x: 0, y: r))
            cross.addLine(to: CGPoint(x: 2 * r, y: r))
            cross.move(to: CGPoint(x: r, y: 0))
            cross.addLine(to: CGPoint(x: r, y: 2 * r))
            context.stroke(cross, with: .color(ink), lineWidth: r * 0.88)
            context.stroke(cross, with: .color(paper), lineWidth: r * 0.52)
            context.fill(
                Path(ellipseIn: CGRect(x: 0.7 * r, y: 0.7 * r, width: 0.6 * r, height: 0.6 * r)),
                with: .color(ink))
        }
    }
}

// Spread the roads out around the centre so a short or curved street
// still has room for a finger. Keep the angles and lane order from the map.
struct JunctionDiagram: View {
    let junction: JunctionView
    let selected: JunctionLane?
    let phase: SignalPhase?
    let showsSigns: Bool
    // A tap on a way out joins the selected lane to it, or cuts it off.
    var link: ((JunctionLane) -> Void)?
    var choose: (JunctionLane) -> Void

    var body: some View {
        GeometryReader { view in
            let center = CGPoint(x: view.size.width / 2, y: view.size.height / 2)
            let width = min(17, 74 / CGFloat(junction.lanes.map(\.count).max() ?? 1) / 2)
            let radius = min(center.x, center.y) - 25
            let arms = showsSigns ? junction.approaches : junction.entries
            Canvas { ctx, _ in
                for outline in [true, false] {
                    for lane in junction.lanes {
                        var road = Path()
                        road.move(to: position(lane, center, 0, width))
                        road.addLine(to: position(lane, center, radius * 4, width))
                        let chosen = showsSigns && selected?.road == lane.road && lane.incoming
                        ctx.stroke(
                            road, with: .color(outline ? ink : (chosen ? sun : paper)),
                            style: StrokeStyle(lineWidth: width + (outline ? 4 : 1), lineCap: .round))
                    }
                }
                for lane in junction.lanes {
                    let end = position(lane, center, radius, width)
                    if !lane.incoming {
                        var arrow = ctx
                        arrow.translateBy(x: end.x, y: end.y)
                        arrow.rotate(by: .radians(lane.bearing))
                        arrow.draw(
                            Image(systemName: "arrow.up"), in: CGRect(x: -5, y: -7, width: 10, height: 14))
                    }
                }
                if !showsSigns {
                    drawLinks(&ctx, center: center, radius: radius, width: width)
                }
            }
            ForEach(arms, id: \.id) { lane in
                let active = showsSigns ? selected?.road == lane.road : selected?.id == lane.id
                let colour: Color =
                    if let phase {
                        phase.serves(lane.id) ? .green : .red
                    } else { active ? sun : paper }
                Button {
                    choose(lane)
                } label: {
                    Group {
                        if showsSigns && lane.sign != 0 {
                            SignIcon(kind: lane.sign).frame(width: 19, height: 19)
                        } else {
                            Image(systemName: "arrow.down").font(.caption.bold())
                                .rotationEffect(.radians(lane.bearing))
                        }
                    }
                    .frame(width: showsSigns ? 30 : width + 1, height: showsSigns ? 30 : width + 1)
                    .background(colour, in: Circle()).overlay(Circle().stroke(ink, lineWidth: 1.6))
                    .frame(width: 44, height: 44).contentShape(Circle())
                }
                .accessibilityLabel("From \(lane.label)")
                .position(position(lane, center, radius, width))
            }
            // On a wide road the 44 pt hit areas overlap. Pick the closest
            // lane, with the full-size labelled buttons below as an alternative.
            // The same goes for the ways out beside the lanes. Their list is below.
            if link != nil || arms.contains(where: { $0.count > 1 }) {
                Color.clear.contentShape(Rectangle()).onTapGesture { tap in
                    func distance(_ lane: JunctionLane) -> CGFloat {
                        let p = position(lane, center, radius, width)
                        return hypot(p.x - tap.x, p.y - tap.y)
                    }
                    let ends = link == nil ? arms : arms + junction.exits
                    guard let lane = ends.min(by: { distance($0) < distance($1) }), distance(lane) <= 24 else { return }
                    if lane.incoming { choose(lane) } else { link?(lane) }
                }
            }
        }
        .background(Color(red: 0.74, green: 0.87, blue: 0.56))
        .clipShape(RoundedRectangle(cornerRadius: 18))
        // A drawing with signs of a fixed size. The words are below it.
        .dynamicTypeSize(.large)
    }

    private func drawLinks(_ ctx: inout GraphicsContext, center: CGPoint, radius: CGFloat, width: CGFloat) {
        for entry in junction.entries where phase != nil || entry.id == selected?.id {
            if link != nil {
                for exit in junction.exits where !entry.exits.contains(exit.id) {
                    ctx.stroke(way(from: entry, to: exit, center, radius, width), with: .color(ink.opacity(0.55)),
                               style: StrokeStyle(lineWidth: 2, lineCap: .round, dash: [3, 6]))
                }
            }
            for exit in junction.exits where entry.exits.contains(exit.id) {
                let movement = phase?.movements.first { $0.entry == entry.id && $0.exit == exit.id }
                let active = phase == nil || movement != nil
                let colour: Color = phase == nil ? .blue : active ? .green : .red.opacity(0.26)
                ctx.stroke(
                    way(from: entry, to: exit, center, radius, width), with: .color(colour),
                    style: StrokeStyle(
                        lineWidth: active ? 4 : 2, lineCap: .round,
                        dash: movement?.protected == false ? [5, 6] : []))
            }
        }
    }

    private func way(from entry: JunctionLane, to exit: JunctionLane, _ center: CGPoint, _ radius: CGFloat,
                     _ width: CGFloat) -> Path {
        var way = Path()
        way.move(to: position(entry, center, radius - 7, width))
        way.addCurve(
            to: position(exit, center, radius - 12, width),
            control1: position(entry, center, 5, width),
            control2: position(exit, center, 5, width))
        return way
    }

    private func position(_ lane: JunctionLane, _ center: CGPoint, _ distance: CGFloat, _ width: CGFloat)
        -> CGPoint
    {
        let outward = lane.bearing
        let paired = junction.lanes.contains { $0.road == lane.road && $0.incoming != lane.incoming }
        var across = CGFloat(lane.count) - CGFloat(lane.index) - 0.5
        if !paired { across -= CGFloat(lane.count) / 2 }
        let offset = across * width * (lane.incoming ? -1 : 1)
        return CGPoint(
            x: center.x + sin(outward) * distance + cos(outward) * offset,
            y: center.y - cos(outward) * distance + sin(outward) * offset)
    }
}

struct SignIcon: View {
    let kind: UInt32

    var body: some View {
        if kind == 0 {
            Image(systemName: "minus.circle").font(.title2)
        } else {
            Canvas { ctx, size in
                let count = kind == 1 ? 3 : 8
                let offset = kind == 1 ? CGFloat.pi / 2 : .pi / 8
                let r = size.width / 2
                ctx.translateBy(x: r, y: kind == 1 ? r * 0.8 : r)
                var path = Path()
                for i in 0..<count {
                    let a = offset + CGFloat(i) * 2 * .pi / CGFloat(count)
                    let p = CGPoint(x: r * cos(a), y: r * sin(a))
                    if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
                }
                path.closeSubpath()
                ctx.fill(path, with: .color(Color(red: 0.89, green: 0.18, blue: 0.16)))
                ctx.scaleBy(x: 0.67, y: 0.67)
                if kind == 1 {
                    ctx.fill(path, with: .color(.white))
                } else {
                    ctx.stroke(path, with: .color(.white), lineWidth: 1.4)
                }
            }
        }
    }
}
