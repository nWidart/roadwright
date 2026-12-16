import SwiftUI

struct TownOverview: View {
    @ObservedObject var session: Session
    @State private var town: TownProgress?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Town overview").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    if let town { Text(town.clock).font(.caption) }
                }
                Spacer()
                Button("Done") { dismiss() }
                    .font(.subheadline.bold()).padding(.horizontal, 16)
                    .frame(minHeight: 44).background(sun, in: Capsule())
            }
            if let town {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        summary(town)
                        LandButton(session: session, missions: town.mission != nil)
                        if let mission = town.mission {
                            MissionCard(mission: mission)
                            rewards(mission.next)
                        } else {
                            Text("Missions are off with unlimited buildings.")
                        }
                        results(town.lastDay)
                    }
                    .padding(2).padding(.bottom, 16)
                }
                .scrollBounceBehavior(.basedOnSize)
            } else {
                ProgressView().frame(maxHeight: .infinity)
            }
        }
        .padding(.horizontal, 16).padding(.top, 16)
        .foregroundStyle(ink).tint(ink).font(.subheadline).monospacedDigit().buttonStyle(.plain)
        .presentationBackground(paper).presentationCornerRadius(28).presentationDragIndicator(.visible)
        .task(id: session.status?.freeBuild) { town = await session.townProgress() }
        .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
    }

    private func summary(_ town: TownProgress) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("City level \(town.level)").font(.headline).accessibilityAddTraits(.isHeader)
            if !town.scenario.isEmpty {
                let completed = town.level > 1 && town.mission != nil
                Label(scenarioName(town.scenario) + (completed ? " · Complete" : ""),
                      systemImage: completed ? "checkmark.circle.fill" : "flag.fill")
                    .font(.subheadline.bold())
            }
            Divider()
            LabeledContent("Population", value: town.people.formatted())
            let happiness = town.happiness?.formatted(.percent.precision(.fractionLength(0)))
            LabeledContent("Happiness", value: happiness ?? "No residents")
            LabeledContent("Budget", value: town.freeBuild ? "Free build" : "$\(town.budget.formatted())")
            LettersLink(session: session)
            if session.sandbox {
                Text("Sandbox · Roads and buses are free. No daily earnings.")
            } else {
                Toggle("Free build", isOn: Binding(
                    get: { session.status?.freeBuild ?? town.freeBuild },
                    set: { session.setFreeBuild($0) }
                ))
                Text("With Free build on, roads and buses are free and the day pays nothing. This setting stays with this town.")
                    .font(.footnote)
                if !town.freeBuild { AccountsLink(session: session) }
            }
            StatisticsLink(session: session) { dismiss() }
        }
        .padding(14).background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }

    private func scenarioName(_ name: String) -> String {
        switch name {
        case "river": "River crossing"
        case "freight": "Freight district"
        case "peak": "Morning peak"
        default: name.capitalized
        }
    }

    private func rewards(_ reward: LevelReward) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Label("Level \(reward.level) · \(reward.theme)", systemImage: "star.fill")
                .font(.headline).accessibilityAddTraits(.isHeader)
            Text(reward.summary).bold()
            if !reward.unlocks.isEmpty {
                Text("Unlocks \(reward.unlocks.formatted(.list(type: .and)))")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14)
        .background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }

    private func results(_ day: DayResult?) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let day {
                Text("Day \(day.day) results").font(.headline).accessibilityAddTraits(.isHeader)
                if day.workers == 0 {
                    Text("Nobody had a shift.")
                } else {
                    LabeledContent("Workers on time", value: "\(day.onTime) of \(day.workers)")
                }
                if day.earned == 0 {
                    Text("Free build was on. No payment at midnight.")
                } else {
                    LabeledContent("Income", value: "$\(day.earned.formatted())")
                    LabeledContent("Road upkeep", value: "$\(day.upkeep.formatted())")
                    let net = Int(day.earned) - Int(day.upkeep)
                    LabeledContent("At midnight", value: (net < 0 ? "−$" : "+$") + abs(net).formatted()).bold()
                }
            } else {
                Text("Day results").font(.headline).accessibilityAddTraits(.isHeader)
                Text("The first results arrive at midnight.")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }
}
