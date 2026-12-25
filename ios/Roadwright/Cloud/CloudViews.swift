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

struct CloudAccount: View {
    @ObservedObject var cloud: CloudSaves
    let session: Session
    var openCloud: (() -> Void)?
    @State private var signingOut = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let user = cloud.user {
                HStack {
                    Label(user.email ?? "Signed in", systemImage: "person.crop.circle.fill")
                        .font(.subheadline.bold()).lineLimit(1).truncationMode(.middle)
                        .minimumScaleFactor(0.85)
                    Spacer()
                    Button("Sign out") { signingOut = true }.font(.subheadline).fixedSize().frame(minHeight: 44)
                        .confirmationDialog("Sign out on this device?", isPresented: $signingOut, titleVisibility: .visible) {
                            Button("Sign out") { cloud.signOut() }
                        } message: {
                            Text("Local towns stay visible on this device. Cloud backups stay in your account.")
                        }
                }
                if let openCloud {
                    Button(action: openCloud) {
                        HStack {
                            Label("Cloud saves", systemImage: "icloud.and.arrow.down")
                            Spacer()
                            Image(systemName: "chevron.right").font(.caption.bold())
                        }
                        .frame(minHeight: 44).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                Text("New towns back up automatically. Choose Upload in Towns for older saves.")
                    .foregroundStyle(ink.opacity(0.75))
                PageLink(title: "Delete account", page: WebPage.deleteAccount)
            } else if cloud.canSignIn {
                GoogleButton(cloud: cloud, session: session)
                Text("Sign-in is optional. Towns save on this device. Sign in to back up new games or upload existing towns.")
            }
            if cloud.busy { ProgressView().controlSize(.small) }
            if let notice = cloud.notice { Text(notice).bold() }
        }
        .font(.subheadline)
        .padding(14).catalogueCard(false)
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
