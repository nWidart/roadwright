import SwiftUI

struct TownOverview: View {
    @ObservedObject var session: Session
    var goalsOnly = false
    var trafficFirst = false
    @AppStorage("showLevelHints") private var showHints = true
    @State private var town: TownProgress?
    @State private var queue: QueueAdvice?
    @State private var survey: MapPaths?
    @State private var selection: (goal: MissionGoal, level: UInt32, map: MapPaths)?
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(goalsOnly ? "Level \(session.status?.level ?? 1)" : "Town overview")
                        .font(.title2.bold()).accessibilityAddTraits(.isHeader)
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
                        if trafficFirst { TrafficResults(town: town, guide: guide, queue: queue, review: review) }
                        if let objective = town.objective {
                            ObjectiveCard(objective: objective, guide: guide)
                        }
                        if !goalsOnly {
                            summary(town)
                            results(town.lastDay)
                        }
                        if !trafficFirst && (!goalsOnly || town.trafficBlocked) {
                            TrafficResults(town: town, guide: guide, queue: queue, review: review)
                        }
                        if town.trafficBlocked && queue == nil {
                            Button {
                                if let survey, session.showCongestion(on: survey) { dismiss() }
                            } label: {
                                Label("Show congestion", systemImage: "road").bold()
                                    .frame(maxWidth: .infinity, minHeight: 44).background(sun, in: Capsule())
                            }
                        }
                        LandButton(session: session, missions: town.mission != nil)
                        if let mission = town.mission {
                            let crossing = town.level == 1 && town.scenario == "river" && mission.challenge?.done == false
                            MissionCard(crossing: crossing, mission: mission, step: town.step) { goal in
                                if let survey { selection = (goal, town.level, survey) }
                            }
                            rewards(mission.next)
                            Toggle("Show map hints", isOn: $showHints)
                                .padding(.horizontal, 4)
                        } else {
                            Text("Missions are off with unlimited buildings.")
                        }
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
        .task(id: session.map.map(ObjectIdentifier.init)) {
            let map = session.map
            await session.waitForInput()
            // Sample once when a blocker appears, never on every clock refresh.
            var sampled = false
            await session.refreshReport {
                let progress = await session.townProgress()
                guard !Task.isCancelled, session.map === map else { return }
                let needed = !goalsOnly || progress?.trafficBlocked == true
                if needed != sampled {
                    let advice = needed ? await session.queueAdvice() : nil
                    guard !Task.isCancelled, session.map === map else { return }
                    queue = advice
                    sampled = needed
                }
                survey = map
                town = progress
            }
        }
        .task(id: selection?.goal) {
            guard let selection else { return }
            if await session.guide(selection.goal, level: selection.level, on: selection.map,
                                   compactHeight: height == .compact) {
                dismiss()
            }
            if !Task.isCancelled { self.selection = nil }
        }
        .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
    }

    private func review(_ report: QueueAdvice, lanes: Bool) {
        guard let survey else { return }
        Task {
            if await session.reviewQueue(report, on: survey, lanes: lanes) { dismiss() }
        }
    }

    private func guide(_ step: NextStep) {
        if let survey { session.guide(step, on: survey) }
        dismiss()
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
                Text("Sandbox · Free roads and buses. No earnings or saves. Choose Exit sandbox to return.")
            } else {
                Toggle("Free build for this town", isOn: Binding(
                    get: { session.status?.freeBuild ?? town.freeBuild },
                    set: { session.setFreeBuild($0) }
                ))
                Text("Free build removes road and bus costs and stops daily earnings. It saves with this town and leaves tool unlocks and missions unchanged.")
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
                Text(day.attendance)
                Text(day.payment).bold()
            } else {
                Text("Day results").font(.headline).accessibilityAddTraits(.isHeader)
                Text("The first results arrive at midnight.")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }
}
