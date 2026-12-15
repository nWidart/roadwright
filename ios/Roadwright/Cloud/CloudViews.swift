import AuthenticationServices
import SwiftUI

struct GoogleButton: View {
    @Environment(\.webAuthenticationSession) private var browser
    @ObservedObject var cloud: CloudSaves
    let session: Session

    var body: some View {
        Button {
            cloud.signIn(session) { login in
                do {
                    let result = try await browser.authenticate(using: login.url, callbackURLScheme: GoogleLogin.scheme)
                    guard let code = login.code(result) else { throw CloudError.login }
                    return code
                } catch let error as ASWebAuthenticationSessionError where error.code == .canceledLogin {
                    throw CancellationError()
                }
            }
        } label: {
            Image("google-sign-in").resizable().scaledToFit().frame(width: 188)
                .frame(height: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Sign in with Google")
        .disabled(cloud.busy)
    }
}

struct CloudMenu: View {
    @ObservedObject var cloud: CloudSaves
    let session: Session
    let open: () -> Void

    var body: some View {
        Group {
            if cloud.user == nil {
                GoogleButton(cloud: cloud, session: session)
            } else {
                Button(action: open) {
                    Label("Cloud saves", systemImage: "icloud")
                        .font(.subheadline.bold()).padding(.horizontal, 16)
                        .frame(minHeight: 44).background(paper, in: Capsule())
                }
            }
        }
        .onChange(of: cloud.user?.id) { _, id in if id != nil { open() } }
        .onChange(of: cloud.notice) { _, notice in if cloud.user == nil && notice != nil { open() } }
    }
}

struct CloudAccount: View {
    @ObservedObject var cloud: CloudSaves
    let session: Session
    let loaded: () -> Void
    @State private var signingOut = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let user = cloud.user {
                HStack {
                    Label(user.email ?? "Signed in", systemImage: "icloud.fill").font(.subheadline.bold())
                    Spacer()
                    Button("Sign out") { signingOut = true }.font(.subheadline).frame(minHeight: 44)
                        .confirmationDialog("Sign out on this device?", isPresented: $signingOut, titleVisibility: .visible) {
                            Button("Sign out") { cloud.signOut() }
                        } message: {
                            Text("Local towns stay visible on this device. Cloud backups stay in your account.")
                        }
                }
                HStack {
                    NavigationLink {
                        BackupHistory(cloud: cloud, session: session, loaded: loaded)
                    } label: {
                        Label("Cloud history", systemImage: "clock.arrow.circlepath").townAction(primary: false)
                    }
                    Button("Sync now") { cloud.sync(session) }
                        .disabled(cloud.busy).frame(minHeight: 44).padding(.horizontal, 6)
                }
                Text("New towns back up automatically. Choose Upload for an older town.")
            } else {
                GoogleButton(cloud: cloud, session: session)
                Text("Back up new towns and restore saves from the web. Older towns stay here until you upload them.")
            }
            if cloud.busy { ProgressView().controlSize(.small) }
            if let notice = cloud.notice { Text(notice).bold() }
        }
        .font(.subheadline)
        .padding(14).catalogueCard(false)
        .onAppear { cloud.sync(session) }
    }
}

struct BackupControl: View {
    let slot: Slot
    let owner: UUID
    let session: Session

    var body: some View {
        HStack {
            if let link = slot.backup, link.owner != owner {
                Label("Linked to another account", systemImage: "lock")
            } else {
                let linked = slot.backup != nil
                let pending = slot.pending(for: owner)
                Label(pending ? "Upload pending" : linked ? "Local + cloud" : "Local only",
                      systemImage: pending ? "arrow.up.icloud" : linked ? "checkmark.icloud" : "internaldrive")
                Spacer()
                Button {
                    session.setBackup(slot.id, enabled: !linked)
                } label: {
                    Text(linked ? "Stop backup" : "Upload").bold().frame(minHeight: 44)
                        .padding(.horizontal, 12).background(ink.opacity(0.06), in: Capsule())
                }
                .accessibilityLabel((linked ? "Stop backup " : "Upload ") + slot.title)
            }
        }
        .font(.subheadline)
    }
}

private struct BackupHistory: View {
    @ObservedObject var cloud: CloudSaves
    let session: Session
    let loaded: () -> Void

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 12) {
                Text("Restore opens a new local copy. Your current town stays on this device.")
                if let notice = cloud.notice { Text(notice).bold() }
                if cloud.busy { ProgressView() }
                if !cloud.busy && cloud.history.isEmpty && cloud.notice == nil { Text("No backups yet.") }
                let groups = Dictionary(grouping: cloud.history, by: { $0.details.id })
                ForEach(cloud.history) { town in
                    if let versions = groups[town.details.id], versions.first?.id == town.id {
                        VStack(alignment: .leading, spacing: 8) {
                            version(town)
                            if versions.count > 1 {
                                DisclosureGroup("Earlier versions (\(versions.count - 1))") {
                                    ForEach(versions.dropFirst()) { version($0) }
                                }
                            }
                        }
                        .padding(16).catalogueCard(false)
                    }
                }
            }
            .font(.subheadline).padding(18)
        }
        .background(paper)
        .navigationTitle("Cloud history")
        .onDisappear { cloud.cancelRestore() }
    }

    private func version(_ town: CloudTown) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Text(town.details.title.isEmpty ? "My town" : town.details.title).font(.headline)
                let date = (try? Date(town.saved_at, strategy: .iso8601.time(includingFractionalSeconds: true)))
                    ?? (try? Date(town.saved_at, strategy: .iso8601))
                Text(date?.formatted(date: .abbreviated, time: .shortened) ?? town.saved_at)
                Text("\(town.details.people) people").font(.caption)
            }
            Spacer()
            Button("Restore") { cloud.restore(town, session: session, loaded: loaded) }
                .font(.subheadline.bold()).padding(.horizontal, 12).frame(minHeight: 44)
                .background(sun, in: Capsule()).disabled(cloud.busy)
                .accessibilityLabel("Restore " + town.details.title)
        }
    }
}
