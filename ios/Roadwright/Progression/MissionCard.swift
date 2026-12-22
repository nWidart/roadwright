import SwiftUI

// The goals of a level. The rows, their words and what each one shows come
// from the same rules as the card of the web game.
struct MissionCard: View {
    let card: GoalCard
    let run: (GuideStep) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Goals").font(.headline).accessibilityAddTraits(.isHeader)
            list(card.rows)
            if !card.otherRows.isEmpty {
                DisclosureGroup {
                    VStack(alignment: .leading, spacing: 10) { list(card.otherRows) }.padding(.top, 6)
                } label: {
                    Text("Other level goals").bold().multilineTextAlignment(.leading).frame(minHeight: 44)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14).catalogueCard(false)
    }

    private func list(_ rows: [GoalRow]) -> some View {
        ForEach(rows.indices, id: \.self) { index in
            switch rows[index] {
            case .goal(let done, let label, let value, let tone, let show):
                action(show, hint: "Show \(label)") { goal(done, label, value, tone) }
            case .part(let value, let label, let show, let showLabel):
                action(show, hint: showLabel) {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        if !value.isEmpty { Text(value).bold() }
                        Text(label)
                    }
                    .padding(.leading, 24).font(.footnote).foregroundStyle(ink.opacity(0.78))
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            case .note(let text):
                Text(text).font(.footnote).fixedSize(horizontal: false, vertical: true)
            case .button(let button):
                GuideButton(label: button.label, primary: button.primary) { run(button.step) }
            }
        }
    }

    private func goal(_ done: Bool, _ label: String, _ value: String, _ tone: GoalTone) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: done ? "checkmark.circle.fill" : "circle")
                .accessibilityLabel(done ? "Complete" : "In progress")
            // VoiceOver skips the label of a row whose value is empty.
            if value.isEmpty {
                Text(label).frame(maxWidth: .infinity, alignment: .leading)
            } else {
                LabeledContent(label) { Text(value).bold().foregroundStyle(tone.color) }
            }
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func action(_ step: GuideStep?, hint: String, @ViewBuilder content: () -> some View) -> some View {
        if let step {
            Button { run(step) } label: {
                HStack(spacing: 10) {
                    content()
                    Image(systemName: "scope").font(.body.bold()).accessibilityHidden(true)
                }
                .frame(minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityHint(hint)
        } else {
            content()
        }
    }
}

private extension GoalTone {
    var color: Color {
        switch self {
        case .plain: ink
        case .good: Color(red: 0.12, green: 0.42, blue: 0.2)
        case .warning: Color(red: 0.6, green: 0.27, blue: 0.02)
        }
    }
}
