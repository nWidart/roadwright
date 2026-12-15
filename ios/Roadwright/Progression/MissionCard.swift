import SwiftUI

struct MissionCard: View {
    let mission: MissionProgress

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Goals").font(.headline).accessibilityAddTraits(.isHeader)
            if let challenge = mission.challenge {
                goal(challenge.goal, challenge.tally, done: challenge.done)
            }
            goal("Buildings placed", "\(mission.total - mission.unplaced)/\(mission.total)",
                 done: mission.unplaced == 0)
            goal("New buildings with a trip", "\(mission.completed)/\(mission.total)",
                 done: mission.total > 0 && mission.completed == mission.total)
            ForEach(mission.waiting, id: \.reason) { item in
                detail(item.reason, item.count.formatted())
            }
            Divider()
            measurement("traffic flow", mission.flow, mission.targetFlow)
            measurement("building satisfaction", mission.satisfaction, mission.targetSatisfaction)
            ForEach(mission.penalties, id: \.reason) { loss in
                detail(loss.reason, "−" + percent(loss.impact))
            }
            if mission.flow == nil {
                Text("Traffic and satisfaction count once trips are measured at this level.")
                    .font(.footnote)
            } else if mission.hold > 0 {
                ProgressView(value: mission.hold) {
                    Text("Level up · \(percent(mission.hold, digits: 0))").bold()
                }
            }
        }
        .padding(14).catalogueCard(false)
    }

    private func percent(_ value: Float, digits: Int = 1) -> String {
        value.formatted(.percent.precision(.fractionLength(digits)))
    }

    private func measurement(_ title: String, _ value: Float?, _ target: Float) -> some View {
        goal("\(percent(target, digits: 0)) \(title)", value.map { percent($0) } ?? "Pending",
             done: mission.flow != nil && value.map { $0 >= target } == true)
    }

    private func goal(_ title: String, _ value: String, done: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: done ? "checkmark.circle.fill" : "circle")
                .accessibilityLabel(done ? "Complete" : "In progress")
            LabeledContent(title) {
                if !value.isEmpty { Text(value).bold() }
            }
        }
        .accessibilityElement(children: .combine)
    }

    private func detail(_ title: String, _ value: String) -> some View {
        LabeledContent(title, value: value)
            .padding(.leading, 24).font(.footnote).foregroundStyle(ink.opacity(0.78))
    }
}
