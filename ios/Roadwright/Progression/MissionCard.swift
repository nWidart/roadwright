import SwiftUI

struct MissionCard: View {
    let crossing: Bool
    let mission: MissionProgress
    let step: (MissionGoal) -> NextStep?
    let resolve: (MissionGoal) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Goals").font(.headline).accessibilityAddTraits(.isHeader)
            if let challenge = mission.challenge {
                if crossing && challenge.action != nil {
                    Button { resolve(.challenge) } label: {
                        HStack {
                            Text("Follow worker").bold()
                            Spacer()
                            Text("\(challenge.tally) arrived").bold()
                        }
                        .padding(.horizontal, 14).frame(minHeight: 44).background(sun, in: Capsule())
                    }
                    .accessibilityHint("Show the worker and their job across the river")
                } else {
                    goal(.challenge, challenge.goal, challenge.tally, done: challenge.done)
                }
            }
            if crossing {
                Text("Each worker counts once across all days, even if late. Daily results count only on-time shifts.")
                DisclosureGroup("Other level goals") { requirements }
            } else {
                requirements
            }
        }
        .padding(14).catalogueCard(false)
    }

    private var requirements: some View {
        VStack(alignment: .leading, spacing: 10) {
            goal(.placement, "Buildings placed", "\(mission.total - mission.unplaced)/\(mission.total)",
                 done: mission.unplaced == 0)
            goal(.trips, "New buildings with a trip", "\(mission.completed)/\(mission.total)",
                 done: mission.total > 0 && mission.completed == mission.total)
            ForEach(mission.waiting, id: \.reason) { item in
                detail(.waiting(item.reason), item.reason, item.count.formatted())
            }
            Divider()
            measurement(.flow, "traffic flow", mission.flow, mission.targetFlow)
            measurement(.satisfaction, "building satisfaction", mission.satisfaction, mission.targetSatisfaction)
            ForEach(mission.penalties, id: \.reason) { loss in
                detail(.penalty(loss.reason), loss.reason, "−" + percent(loss.impact))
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
    }

    private func percent(_ value: Float, digits: Int = 1) -> String {
        value.formatted(.percent.precision(.fractionLength(digits)))
    }

    private func measurement(_ row: MissionGoal, _ title: String, _ value: Float?, _ target: Float) -> some View {
        goal(row, "\(percent(target, digits: 0)) \(title)", value.map { percent($0) } ?? "Pending",
             done: mission.flow != nil && value.map { $0 >= target } == true)
    }

    private func goal(_ row: MissionGoal, _ title: String, _ value: String, done: Bool) -> some View {
        action(row) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Image(systemName: done ? "checkmark.circle.fill" : "circle")
                    .accessibilityLabel(done ? "Complete" : "In progress")
                LabeledContent(title) {
                    if !value.isEmpty { Text(value).bold() }
                }
            }
            .accessibilityElement(children: .combine)
        }
    }

    private func detail(_ row: MissionGoal, _ title: String, _ value: String) -> some View {
        action(row) {
            LabeledContent(title, value: value)
                .padding(.leading, 24).font(.footnote).foregroundStyle(ink.opacity(0.78))
        }
    }

    @ViewBuilder
    private func action(_ row: MissionGoal, @ViewBuilder content: () -> some View) -> some View {
        if let target = step(row) {
            Button { resolve(row) } label: {
                HStack(spacing: 10) {
                    content()
                    Image(systemName: "scope").font(.body.bold()).accessibilityHidden(true)
                }
                .frame(minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityHint(hint(target, people: row.showPeople))
        } else {
            content()
        }
    }

    private func hint(_ target: NextStep, people: Bool) -> String {
        switch target {
        case .place: "Select an unplaced building"
        case .resident: "Inspect the commuter"
        case .locate: "Show the worst junction on the map"
        default: people ? "Show people at this building" : "Inspect the affected building"
        }
    }
}
