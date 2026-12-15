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
    let reward: LevelReward

    var body: some View {
        VStack(spacing: 2) {
            Label("City level \(reward.level)", systemImage: "star.fill")
                .font(.subheadline.bold())
            Text(reward.summary).font(.caption.bold())
            if !reward.unlocks.isEmpty {
                ViewThatFits(in: .horizontal) {
                    Text(reward.unlocks.joined(separator: " · ")).fixedSize()
                    Text("\(reward.unlocks.count) new roads")
                }.font(.caption)
            }
        }
        .multilineTextAlignment(.center)
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(sun, in: RoundedRectangle(cornerRadius: 18))
        .frame(maxWidth: 340)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .accessibilityElement(children: .combine)
        .onAppear {
            AccessibilityNotification.Announcement("City level \(reward.level). \(reward.summary)").post()
        }
        .allowsHitTesting(false)
    }
}
