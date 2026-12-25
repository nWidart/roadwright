import SwiftUI

struct GameSettings: View {
    let session: Session
    let feedback: GameFeedback
    let openCloud: () -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(alignment: .leading, spacing: 10) {
                        heading("Cloud saves")
                        if session.sandbox {
                            Text("Sandbox changes are never saved. Choose Exit sandbox to return to your saved game.")
                        }
                        CloudAccount(cloud: session.cloud, session: session, openCloud: session.sandbox ? nil : openCloud)
                    }
                    VStack(alignment: .leading, spacing: 10) {
                        heading("Sound & haptics")
                        FeedbackSettings(feedback: feedback)
                    }
                    if session.hasFreeBuild {
                        VStack(alignment: .leading, spacing: 10) {
                            heading("This town")
                            FreeBuildSetting(session: session)
                        }
                    }
                    VStack(alignment: .leading, spacing: 10) {
                        heading("Privacy")
                        PageLink(title: "Privacy policy", page: WebPage.privacyPolicy)
                            .padding(.horizontal, 16).padding(.vertical, 4)
                            .catalogueCard(false)
                    }
                }
                .font(.subheadline.weight(.medium))
                .frame(maxWidth: 560)
                .padding(18)
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(paper)
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .foregroundStyle(ink)
        .tint(ink)
        .preferredColorScheme(.light)
        .presentationBackground(paper)
        .presentationDragIndicator(.visible)
    }

    private func heading(_ title: String) -> some View {
        Text(title).font(.title3.bold()).accessibilityAddTraits(.isHeader)
    }
}

private struct FreeBuildSetting: View {
    @ObservedObject var session: Session

    var body: some View {
        Toggle(isOn: Binding(
            get: { session.status?.freeBuild ?? false },
            set: { session.setFreeBuild($0) }
        )) {
            Label("Free build", systemImage: "hammer.fill")
        }
        .frame(minHeight: 52)
        .padding(.horizontal, 16).padding(.vertical, 4)
        .catalogueCard(false)
        Text("Free roads and buses, but no daily pay.")
            .font(.footnote).foregroundStyle(ink.opacity(0.75))
    }
}
