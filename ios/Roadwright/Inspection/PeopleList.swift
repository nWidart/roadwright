import SwiftUI

// Who lives or works in a building, those worst off first. A tap on one opens
// the resident.
struct PeopleList: View {
    let session: Session
    let residents: Bool
    let facts: [PanelFact]
    let rows: [PersonRow]
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        // Numbers above their labels, side by side. Large text takes a line each.
        if typeSize.isAccessibilitySize {
            ForEach(facts, id: \.label) { Text("\($0.value) \($0.label)").bold() }
        } else {
            HStack(alignment: .top, spacing: 6) {
                ForEach(facts, id: \.label) { fact in
                    VStack {
                        Text(fact.value).font(.subheadline.bold())
                        Text(fact.label).font(.caption)
                    }
                    .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 4).padding(.vertical, 6).frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 10))
                    .accessibilityElement(children: .combine)
                }
            }.fixedSize(horizontal: false, vertical: true)
        }
        if rows.isEmpty { Text(residents ? "Nobody lives here yet." : "Nobody works here yet.") }
        ForEach(rows) { row in
            Divider()
            Button { session.inspectPerson(row.id) } label: { PersonLine(row: row) }
                .accessibilityLabel(row.spoken)
        }
    }
}

private struct PersonLine: View {
    let row: PersonRow
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let person = row.person
        let large = typeSize.isAccessibilitySize
        HStack(spacing: 8) {
            if !large { FeelingFace(feeling: person.feeling) }
            VStack(alignment: .leading, spacing: 3) {
                (large ? AnyLayout(VStackLayout(alignment: .leading)) : AnyLayout(HStackLayout(spacing: 6))) {
                    Text(person.name).bold()
                    if person.letter {
                        Text("letter").font(.caption2.bold()).padding(.horizontal, 5).padding(.vertical, 1)
                            .background(sun, in: RoundedRectangle(cornerRadius: 6))
                            .overlay { RoundedRectangle(cornerRadius: 6).stroke(ink) }
                    }
                }
                Text(person.doing).fontWeight(person.stuck ? .bold : .regular)
                    .foregroundStyle(person.stuck ? CardPaper.badInk : ink)
                Text(row.notes.feeling)
                if large { drive }
            }.fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if !large { drive }
            Image(systemName: "chevron.right")
        }
        .multilineTextAlignment(.leading).frame(minHeight: 48).contentShape(Rectangle())
    }

    // How long their drive takes against a quick one, on the paper of its pace.
    private var drive: some View {
        let pace = row.notes.pace
        let paper: Color = switch pace {
        case .none: .clear
        case .quick: CardPaper.good
        case .slow: CardPaper.fair
        case .bad: CardPaper.bad
        }
        return Text(row.notes.drive).font(.caption.bold()).foregroundStyle(pace == .bad ? CardPaper.badInk : ink)
            .padding(.horizontal, 6).padding(.vertical, 2)
            .background(paper, in: RoundedRectangle(cornerRadius: 7))
            .overlay { RoundedRectangle(cornerRadius: 7).stroke(ink.opacity(pace == .none ? 0.2 : 0.4)) }
    }
}

// The face of a feeling, as the web draws it on a square of 22. The words
// beside it say the same.
private struct FeelingFace: View {
    let feeling: String

    var body: some View {
        Canvas { context, size in
            context.scaleBy(x: size.width / 22, y: size.width / 22)
            let face = Path(ellipseIn: CGRect(x: 1.5, y: 1.5, width: 19, height: 19))
            context.fill(face, with: .color(skin))
            context.stroke(face, with: .color(ink), lineWidth: 1.6)
            var lines = Path(), full = Path()
            func bow(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ depth: CGFloat, in path: inout Path) {
                path.move(to: CGPoint(x: x, y: y))
                path.addQuadCurve(to: CGPoint(x: x + width, y: y), control: CGPoint(x: x + width / 2, y: y + depth))
            }
            func eyes(_ x: CGFloat, _ y: CGFloat) {
                for x in [x, 22 - x] { full.addEllipse(in: CGRect(x: x - 1.1, y: y - 1.1, width: 2.2, height: 2.2)) }
            }
            switch feeling {
            case "happy":
                bow(6.6, 8.9, 2.2, -1.3, in: &lines)
                bow(13.2, 8.9, 2.2, -1.3, in: &lines)
                bow(6.6, 12.2, 8.8, 5.2, in: &full)
            case "all-right":
                eyes(7.8, 9)
                bow(7.4, 13.4, 7.2, 2.4, in: &lines)
            case "bored":
                bow(6.4, 9.2, 2.8, 0, in: &lines)
                bow(12.8, 9.2, 2.8, 0, in: &lines)
                bow(7.8, 14.2, 6.4, 0, in: &lines)
            // Worried: brows up in the middle, and a frown.
            default:
                eyes(7.9, 10.2)
                lines.move(to: CGPoint(x: 6.2, y: 8.2))
                lines.addLine(to: CGPoint(x: 8.8, y: 7.1))
                lines.move(to: CGPoint(x: 15.8, y: 8.2))
                lines.addLine(to: CGPoint(x: 13.2, y: 7.1))
                bow(7.4, 15.2, 7.2, -2.8, in: &lines)
            }
            context.stroke(lines, with: .color(ink), style: StrokeStyle(lineWidth: 1.5, lineCap: .round))
            context.fill(full, with: .color(ink))
        }
        .frame(width: 24, height: 24).accessibilityHidden(true)
    }

    private var skin: Color {
        switch feeling {
        case "happy": Color(uiColor: paint(0x8fd17a))
        case "all-right": sun
        case "bored": Color(uiColor: paint(0xa9c3e6))
        default: Color(uiColor: paint(0xf2695c))
        }
    }
}
