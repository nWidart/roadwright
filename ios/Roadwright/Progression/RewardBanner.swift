import SwiftUI

extension LevelReward {
    var summary: String {
        var items: [String] = []
        if money > 0 { items.append("+$\(money.formatted())") }
        items.append(buildings == 1 ? "1 building" : "\(buildings) buildings")
        if tileTokens > 0 { items.append(tileTokens == 1 ? "1 tile token" : "\(tileTokens) tile tokens") }
        return items.joined(separator: " · ")
    }
}

struct RewardBanner: View {
    let session: Session
    let reward: LevelReward
    let expand: () -> Void
    let goals: () -> Void
    let roads: () -> Void
    let buildings: () -> Void
    let dismiss: () -> Void

    @State private var next: String?

    var body: some View {
        VStack(spacing: 2) {
            Label(reward.level == 2 ? "Level 1 complete · Level 2 unlocked" : "City level \(reward.level)", systemImage: "star.fill")
                .font(.subheadline.bold())
            Text(reward.summary).font(.caption.bold())
            if !reward.unlocks.isEmpty {
                ViewThatFits(in: .horizontal) {
                    Text(reward.unlocks.joined(separator: " · ")).fixedSize()
                    Text("\(reward.unlocks.count) new roads")
                }.font(.caption)
            }
            if let next { Text("Next · \(next)").font(.caption.bold()) }
            HStack(spacing: 8) {
                if reward.tileTokens > 0, session.map?.snapshot.unlockable.isEmpty == false {
                    Button("Expand map", action: expand)
                }
                Button("Level \(reward.level) goals", action: goals)
                if reward.level != 2 { Button("Done", action: dismiss) }
            }
            .buttonStyle(.bordered).font(.subheadline.bold()).tint(ink)
            if reward.level == 2 {
                HStack(spacing: 8) {
                    if !reward.unlocks.isEmpty { Button("Roads", action: roads) }
                    if reward.buildings > 0 { Button("Buildings", action: buildings) }
                    Button("Done", action: dismiss)
                }
                .buttonStyle(.bordered).font(.subheadline.bold()).tint(ink)
            }
        }
        .multilineTextAlignment(.center)
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(sun, in: RoundedRectangle(cornerRadius: 18))
        .frame(maxWidth: 340)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .accessibilityElement(children: .contain)
        .task(id: reward.level) {
            let town = await session.townProgress()
            guard !Task.isCancelled, town?.level == reward.level else { return }
            next = town?.mission?.challenge?.goal ?? town?.mapHint
        }
        .onAppear {
            AccessibilityNotification.Announcement("City level \(reward.level). \(reward.summary)").post()
        }
    }
}
