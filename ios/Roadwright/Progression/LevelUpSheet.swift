import SwiftUI

// What the player chose in the level up window. Do it once the window has
// closed, since only one sheet can show at a time.
enum LevelUpChoice {
    case expand, secondTown, goals
    case place(UInt32)
    case tool(NewTool)
}

extension LevelUpWindow: Identifiable {
    public var id: String { title }
}

// The level up window of the web game: the reward, each new building and
// each new tool.
struct LevelUpSheet: View {
    let window: LevelUpWindow
    let choose: (LevelUpChoice?) -> Void
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(spacing: 14) {
                    VStack(spacing: 2) {
                        Text(window.kicker).font(.subheadline.bold())
                        Text(window.title).font(.title.bold()).accessibilityAddTraits(.isHeader)
                    }
                    rewards
                    if !window.buildings.isEmpty { buildings }
                    if !window.unlocks.isEmpty { unlocks }
                }
                .multilineTextAlignment(.center)
                .padding(.horizontal, 16).padding(.top, 24).padding(.bottom, 12)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicatorsFlash(onAppear: true)
            Button { choose(nil) } label: { Text("Continue").capsuleAction() }
                .padding(.horizontal, 16).padding(.vertical, 8)
        }
        .foregroundStyle(ink).tint(ink).font(.subheadline).monospacedDigit().buttonStyle(CardPress())
        .preferredColorScheme(.light)
        .presentationBackground(paper).presentationCornerRadius(28).presentationDragIndicator(.visible)
        .presentationDetents([.large])
        .onAppear {
            AccessibilityNotification.Announcement(
                [window.kicker, window.title, window.money].filter { !$0.isEmpty }.joined(separator: " · ")
            ).post()
        }
    }

    private var rewards: some View {
        VStack(spacing: 8) {
            if !window.money.isEmpty {
                Text(window.money).font(.headline).padding(.horizontal, 16).frame(minHeight: 44)
                    .background(sun, in: Capsule())
            }
            if !window.expand.isEmpty { step(window.expand, "square.grid.3x3.square", .expand) }
            if !window.secondTown.isEmpty { step(window.secondTown, "map", .secondTown) }
            step(window.goals, "star.fill", .goals)
        }
    }

    private func step(_ text: String, _ icon: String, _ choice: LevelUpChoice) -> some View {
        Button { choose(choice) } label: {
            HStack(spacing: 10) {
                Image(systemName: icon)
                Text(text).bold().multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.caption.bold())
            }
            .padding(.horizontal, 14).padding(.vertical, 6).frame(minHeight: 48)
            .catalogueCard(false).contentShape(Rectangle())
        }
    }

    private var buildings: some View {
        VStack(spacing: 8) {
            Text("Added to your building deck").font(.headline).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: columns(150), spacing: 8) {
                ForEach(window.buildings, id: \.model) { building in
                    Button { choose(.place(building.model)) } label: { card(building) }
                        .accessibilityElement(children: .combine)
                }
            }
        }
    }

    private func card(_ building: NewBuilding) -> some View {
        VStack(spacing: 4) {
            Image("lot-\(building.model)").resizable().scaledToFit()
                .frame(maxWidth: .infinity).frame(height: 62).padding(.top, 8)
                .background(Color(red: 0.73, green: 0.88, blue: 0.54))
                .accessibilityHidden(true)
            VStack(spacing: 2) {
                Text(building.title).bold()
                Text(building.hint).font(.caption)
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 6).padding(.bottom, 8)
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .catalogueCard(false).contentShape(Rectangle())
    }

    private var unlocks: some View {
        VStack(spacing: 8) {
            Text("Unlocked").font(.headline).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: columns(130), spacing: 8) {
                ForEach(window.unlocks.indices, id: \.self) { index in
                    let unlock = window.unlocks[index]
                    if window.pickTools {
                        Button { choose(.tool(unlock.tool)) } label: {
                            name(unlock).catalogueCard(false).contentShape(Rectangle())
                        }
                        .accessibilityHint("Open this tool")
                    } else {
                        name(unlock).background(ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 15))
                    }
                }
            }
        }
    }

    private func name(_ unlock: NewUnlock) -> some View {
        Text(unlock.name).bold().padding(8)
            .frame(maxWidth: .infinity, minHeight: 44, maxHeight: .infinity)
    }

    private func columns(_ width: CGFloat) -> [GridItem] {
        typeSize.isAccessibilitySize ? [GridItem(.flexible())] : [GridItem(.adaptive(minimum: width), spacing: 8)]
    }
}
