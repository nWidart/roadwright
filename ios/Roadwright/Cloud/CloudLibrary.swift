import SwiftUI

struct CloudLibrary: View {
    @ObservedObject var cloud: CloudSaves
    let session: Session
    let user: Login.User
    let loaded: () -> Void

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 14) {
                HStack {
                    Label(user.email ?? "Signed in", systemImage: "icloud.fill")
                        .font(.subheadline.bold())
                    Spacer()
                    if cloud.busy && cloud.downloading == nil {
                        ProgressView().accessibilityLabel("Syncing cloud saves")
                    }
                }
                if let notice = cloud.notice {
                    Text(notice).font(.subheadline)
                }
                if !cloud.history.isEmpty {
                    Text("Each download opens a new local copy. Your other towns stay as they are.")
                        .font(.subheadline).foregroundStyle(ink.opacity(0.75))
                    ForEach(CloudGame.group(cloud.history)) { game in
                        VStack(alignment: .leading, spacing: 12) {
                            version(game.latest)
                            if !game.earlier.isEmpty {
                                DisclosureGroup("Earlier versions (\(game.earlier.count))") {
                                    ForEach(game.earlier) { town in
                                        Divider().padding(.vertical, 8)
                                        version(town, earlier: true)
                                    }
                                }
                                .font(.subheadline.bold())
                            }
                        }
                        .padding(16).catalogueCard(false)
                    }
                } else if !cloud.busy && cloud.notice == nil {
                    ContentUnavailableView {
                        Label("No cloud saves yet", systemImage: "icloud")
                    } description: {
                        Text("Choose Upload under On device, or upload a town on the web with this Google account.")
                    }
                }
            }
            .padding(18)
        }
        .onDisappear { cloud.cancelRestore() }
    }

    private func version(_ town: CloudTown, earlier: Bool = false) -> some View {
        let title = town.details.title.isEmpty ? "My town" : town.details.title
        let date = (try? Date(town.saved_at, strategy: .iso8601.time(includingFractionalSeconds: true)))
            ?? (try? Date(town.saved_at, strategy: .iso8601))
        let downloading = cloud.downloading == town.id
        return VStack(alignment: .leading, spacing: 8) {
            Text(title).font(earlier ? .headline : .title3.bold())
            ViewThatFits(in: .horizontal) {
                HStack { details(town, date) }
                VStack(alignment: .leading) { details(town, date) }
            }
            .font(.subheadline).foregroundStyle(ink.opacity(0.75))
            Button {
                cloud.restore(town, session: session, loaded: loaded)
            } label: {
                HStack {
                    if downloading {
                        ProgressView()
                        Text("Downloading…")
                    } else {
                        Label("Download & Play", systemImage: "icloud.and.arrow.down")
                    }
                }
                .capsuleAction(primary: !earlier)
            }
            .accessibilityLabel(downloading ? "Downloading \(title)" : "Download and play \(title)")
            .disabled(cloud.busy)
        }
    }

    @ViewBuilder private func details(_ town: CloudTown, _ date: Date?) -> some View {
        Label("\(town.details.people)", systemImage: "person.2.fill")
            .accessibilityLabel("\(town.details.people) people")
        Spacer(minLength: 4)
        Text(date?.formatted(date: .abbreviated, time: .shortened) ?? town.saved_at)
    }
}
