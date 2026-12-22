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
    @State private var glance: TownGlance?
    @State private var queue = QueueReview()
    @State private var survey: MapPaths?
    @State private var roads: RoadReport?
    @State private var next: [NewUnlock] = []
    @State private var roadsOpen = false
    // Count the taps on Review traffic, so that each one scrolls there.
    @State private var reviews = 0
    @AccessibilityFocusState private var heard: RoadChanges.Part?
    @State private var request: GuideRequest?
    @State private var size = CGSize.zero
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.dismiss) private var dismiss

    private var goalsOnly: Bool { page == .goals }

    var body: some View {
        VStack(spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(goalsOnly ? "City Level \(session.status?.level ?? 1)" : "Town overview")
                        .font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    if goalsOnly, let card = town?.card {
                        Text(card.heading).font(.subheadline.bold())
                    } else if !typeSize.isAccessibilitySize { now }
                }
                Spacer()
                Button("Done") { dismiss() }
                    .font(.subheadline.bold()).padding(.horizontal, 16)
                    .frame(minHeight: 44).background(sun, in: Capsule())
            }
            if let town {
                ScrollViewReader { scroll in ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        // Let large text scroll away with the rest.
                        if typeSize.isAccessibilitySize { now }
                        if let queue = queue.current(on: session.map) { QueueCard(queue: queue, review: review).id("queue") }
                        if !goalsOnly {
                            numbers(town)
                            if !town.scenario.isEmpty { scenario(town) }
                        }
                        if let card = town.card, !card.guide.isEmpty { nextStep(card) }
                        if let objective = town.objective {
                            ObjectiveCard(objective: objective, guide: guide)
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
                .onChange(of: reviews) { scroll.scrollTo("queue", anchor: .top) }
                .task {
                    guard page == .traffic || page == .roads else { return }
                    scroll.scrollTo("roads", anchor: .top)
                    // VoiceOver goes to the top of a new sheet first.
                    try? await Task.sleep(for: .milliseconds(700))
                    if !Task.isCancelled { heard = page == .traffic ? .comparison : .title }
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
            if queue.unread && !goalsOnly, let map {
                let advice = await session.queueAdvice()
                guard !Task.isCancelled, session.map === map else { return }
                queue.set(advice, on: map)
            }
            await session.refreshReport {
                let progress = await session.townProgress()
                let numbers = goalsOnly ? nil : await session.townGlance()
                let report = goalsOnly ? nil : await session.roadReport()
                let unlocks = await session.nextUnlocks()
                guard !Task.isCancelled, session.map === map else { return }
                survey = map
                town = progress
                glance = numbers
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
                    queue.set(advice, on: request.map)
                    reviews += 1
                    return
                }
                if await session.follow(step, on: request.map, compactHeight: height == .compact) { dismiss() }
            }
        }
        .onAppear { roadsOpen = page == .roads || page == .traffic }
        // Another town has its own queue.
        .onChange(of: session.loading) { _, loading in if loading { queue = QueueReview() } }
        .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
        .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
    }

    @ViewBuilder private var now: some View {
        if let town, let glance { Text("\(town.clock) · \(glance.people)").font(.caption) }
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

    @ViewBuilder private func numbers(_ town: TownProgress) -> some View {
        if let glance {
            TownNumbers(vitals: glance.vitals, shown: session.overlay?.layer) { vital in
                if let survey, session.show(vital, on: survey) { dismiss() }
            }
            if let growth = glance.growth { GrowthCard(growth: growth) }
            if let day = glance.lastDay { LastDayCard(day: day) }
        }
        VStack(alignment: .leading, spacing: 4) {
            StatisticsLink(session: session) { dismiss() }
            if !town.freeBuild { FinancesLink(session: session) }
            LettersLink(session: session)
        }
        .padding(.horizontal, 14).padding(.vertical, 6).catalogueCard(false)
        if roads != nil || !town.comparison.isEmpty {
            RoadChanges(comparison: town.comparison, report: roads, expanded: $roadsOpen, heard: $heard) { queue in
                guard let survey else { return }
                Task { if await session.review(queue, on: survey) { dismiss() } }
            }
            .id("roads")
        }
        if !town.delays.isEmpty { WorstJunctions(delays: town.delays, guide: guide) }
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

    private func scenario(_ town: TownProgress) -> some View {
        let completed = town.level > 1 && town.mission != nil
        return Label(scenarioName(town.scenario) + (completed ? " · Complete" : ""),
                     systemImage: completed ? "checkmark.circle.fill" : "flag.fill")
            .font(.subheadline.bold()).padding(.horizontal, 4)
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
