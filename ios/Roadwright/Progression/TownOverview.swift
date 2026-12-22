import SwiftUI

enum OverviewPage: Identifiable {
    case goals, town, traffic, roads
    var id: Self { self }
}

// Each tap is a new request, also when it asks for the same step again.
private struct GuideRequest: Identifiable {
    enum Action { case step(GuideStep), sketch(String) }
    let id = UUID()
    let map: MapPaths
    let action: Action
}

struct TownOverview: View {
    @ObservedObject var session: Session
    let page: OverviewPage
    @AppStorage("showLevelHints") private var showHints = true
    @State private var town: TownProgress?
    @State private var queue: QueueAdvice?
    @State private var survey: MapPaths?
    @State private var roads: RoadReport?
    @State private var next: [NewUnlock] = []
    @State private var roadsOpen = false
    // Count the taps on Review traffic, so that each one scrolls there.
    @State private var reviews = 0
    @State private var request: GuideRequest?
    @State private var size = CGSize.zero
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dismiss) private var dismiss

    private var goalsOnly: Bool { page == .goals }
    private var trafficFirst: Bool { page == .traffic || page == .roads }

    var body: some View {
        VStack(spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(goalsOnly ? "City Level \(session.status?.level ?? 1)" : "Town overview")
                        .font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    if goalsOnly, let card = town?.card {
                        Text(card.heading).font(.subheadline.bold())
                    } else if let town {
                        Text(town.clock).font(.caption)
                    }
                }
                Spacer()
                Button("Done") { dismiss() }
                    .font(.subheadline.bold()).padding(.horizontal, 16)
                    .frame(minHeight: 44).background(sun, in: Capsule())
            }
            if let town {
                ScrollViewReader { scroll in ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        if trafficFirst || reviews > 0 { traffic(town).id("traffic") }
                        if let card = town.card, !card.guide.isEmpty { nextStep(card) }
                        if let objective = town.objective {
                            ObjectiveCard(objective: objective, guide: guide)
                        }
                        if !goalsOnly {
                            summary(town)
                            results(town)
                            if !trafficFirst && reviews == 0 { traffic(town) }
                        }
                        LandButton(session: session, missions: town.mission != nil)
                        if let mission = town.mission, let card = town.card {
                            MissionCard(card: card, run: run)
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
                .onChange(of: reviews) { scroll.scrollTo("traffic", anchor: .top) }
                .task(id: roadsOpen && roads != nil) {
                    if page == .roads && roadsOpen { scroll.scrollTo("roads", anchor: .top) }
                }
                }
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
            if page == .roads { roadsOpen = true }
            // Sample the queue once, never on every clock refresh.
            let advice = goalsOnly ? nil : await session.queueAdvice()
            guard !Task.isCancelled, session.map === map else { return }
            queue = advice
            await session.refreshReport {
                let progress = await session.townProgress()
                let report = goalsOnly ? nil : await session.roadReport()
                let unlocks = await session.nextUnlocks()
                guard !Task.isCancelled, session.map === map else { return }
                survey = map
                town = progress
                roads = report
                next = unlocks
            }
        }
        .task(id: request?.id) {
            guard let request else { return }
            switch request.action {
            case .sketch(let joined):
                if await session.sketchStreet(joined, on: request.map, in: size) { dismiss() }
            case .step(let step):
                if step == .reviewTraffic, let advice = await session.queueAdvice() {
                    guard !Task.isCancelled else { return }
                    queue = advice
                    reviews += 1
                    return
                }
                if await session.follow(step, on: request.map, compactHeight: height == .compact) { dismiss() }
            }
        }
        .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
        .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
    }

    private func run(_ step: GuideStep) {
        if let survey { request = GuideRequest(map: survey, action: .step(step)) }
    }

    private func nextStep(_ card: GoalCard) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Next step").font(.headline).accessibilityAddTraits(.isHeader)
            GoalGuide(items: card.guide, street: session.goalHelp.street(on: session.map), run: run) { joined in
                if let survey { request = GuideRequest(map: survey, action: .sketch(joined)) }
            } hide: {
                session.hideStreet()
            }
        }
        .padding(14).catalogueCard(false)
    }

    private func traffic(_ town: TownProgress) -> some View {
        TrafficResults(town: town, guide: guide, queue: queue, review: review, roads: roads,
                       roadsOpen: $roadsOpen) { queue in
            guard let survey else { return }
            Task { if await session.review(queue, on: survey) { dismiss() } }
        }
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
            if !next.isEmpty {
                Text("Unlocks \(next.map(\.name).formatted(.list(type: .and)))")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14)
        .background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }

    private func results(_ town: TownProgress) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Day results").font(.headline).accessibilityAddTraits(.isHeader)
            Text(town.payRecord)
            if !town.payRules.isEmpty { Text(town.payRules).font(.footnote) }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }
}

extension LevelReward {
    var summary: String {
        var items: [String] = []
        if money > 0 { items.append("+$\(money.formatted())") }
        items.append(buildings == 1 ? "1 building" : "\(buildings) buildings")
        if tileTokens > 0 { items.append(tileTokens == 1 ? "1 tile token" : "\(tileTokens) tile tokens") }
        return items.joined(separator: " · ")
    }
}
