import Combine
import Foundation
import Network

// Local edits never wait for the network. Only one job may rotate credentials,
// read history or upload at a time. Signing out cancels the entire job.
@MainActor
final class CloudSaves: ObservableObject {
    @Published private(set) var user: Login.User?
    @Published private(set) var history: [CloudTown] = []
    @Published private(set) var busy = false
    @Published private(set) var downloading: String?
    @Published private(set) var notice: String?
    private(set) var canSignIn = true
    private var login: Login?
    private let api: Supabase
    private let credentials: LoginStore
    private var job: Task<Void, Never>?
    private var again = false
    private var monitor: NWPathMonitor?
    private var scheduled: Task<Void, Never>?

    init(api: Supabase = Supabase(), credentials: LoginStore = .keychain) {
        self.api = api
        self.credentials = credentials
    }

    deinit {
        monitor?.cancel()
        scheduled?.cancel()
        job?.cancel()
    }

    func start(_ session: Session) {
        guard monitor == nil else { return }
        do {
            login = try credentials.read()
            user = login?.user
        } catch LoginStore.ReadError.missingEntitlement {
            canSignIn = false
            notice = "This build can’t access Keychain. Google sign-in is unavailable. You can still save on this device."
        } catch LoginStore.ReadError.locked {
            notice = "Keychain is locked. Unlock your device and reopen the app to check for a Google account."
        } catch {
            notice = "Couldn’t load your Google session. Sign in again."
        }
        let network = NWPathMonitor()
        network.pathUpdateHandler = { [weak self, weak session] path in
            if path.status == .satisfied {
                Task { @MainActor in
                    if let session { self?.sync(session) }
                }
            }
        }
        monitor = network
        network.start(queue: DispatchQueue(label: "Roadwright.network"))
    }

    func signIn(_ session: Session, authorize: @escaping (GoogleLogin) async throws -> String) {
        guard canSignIn, user == nil, !busy else { return }
        busy = true
        notice = nil
        job = Task {
            do {
                let attempt = GoogleLogin()
                let code = try await authorize(attempt)
                try await remember(api.exchange(attempt, code: code))
                busy = false
                sync(session)
            } catch {
                busy = false
                if !(error is CancellationError) {
                    notice = "Couldn’t sign in. Try Google again. Your towns are still here."
                }
            }
        }
    }

    private func remember(_ new: Login) throws {
        try Task.checkCancellation()
        try credentials.write(new)
        login = new
        user = new.user
    }

    func signOut() {
        do { try credentials.write(nil) } catch {
            notice = "Couldn’t clear your login. Unlock the phone and try again."
            return
        }
        job?.cancel()
        scheduled?.cancel()
        scheduled = nil
        again = false
        downloading = nil
        busy = false
        if let login { Task { try? await api.signOut(login) } }
        login = nil
        user = nil
        notice = nil
        history = []
    }

    // Coalesce the frequent simulation checkpoints, even during continuous play.
    func schedule(_ session: Session) {
        guard let user, scheduled == nil, session.slots.contains(where: { $0.pending(for: user.id) }) else { return }
        scheduled = Task { [weak self, weak session] in
            do { try await Task.sleep(for: .seconds(60)) } catch { return }
            if let session { self?.sync(session) }
        }
    }

    func sync(_ session: Session) {
        guard login != nil else { return }
        scheduled?.cancel()
        scheduled = nil
        if busy { again = true; return }
        run(session) { [self] login in
            try await fetchHistory(login)
            for slot in session.slots where slot.pending(for: login.user.id) {
                do {
                    guard let town = try await session.upload(slot, owner: login.user.id) else { continue }
                    let details = town.details
                    if !history.contains(where: { $0.details.id == details.id && $0.details.revision == details.revision }) {
                        try await api.upload(town, login: login)
                        try await fetchHistory(login)
                    }
                    try Task.checkCancellation()
                    guard history.contains(where: {
                        $0.details.id == details.id && $0.details.revision == details.revision
                    }) else { throw CloudError.unavailable }
                    session.confirm(slot)
                    let paths = CloudTown.obsolete(in: history, for: details)
                    if !paths.isEmpty {
                        try await api.prune(paths, login: login)
                        try Task.checkCancellation()
                        history.removeAll { paths.contains($0.path) }
                    }
                } catch CloudError.tooLarge {
                    notice = "“\(slot.title)” exceeds the 50 MiB cloud limit. Export it locally."
                }
            }
        }
    }

    private func fetchHistory(_ login: Login) async throws {
        let rows = try await api.history(login)
        try Task.checkCancellation()
        history = rows
    }

    func cancelRestore() {
        // Leaving the sheet while downloading must not replace a later game.
        downloading = nil
    }

    func restore(_ town: CloudTown, session: Session, loaded: @escaping () -> Void) {
        guard !busy, !session.loading, history.contains(where: { $0.path == town.path }) else { return }
        downloading = town.id
        run(session) { [self] login in
            let data = try await api.download(town, login: login)
            try Task.checkCancellation()
            guard downloading == town.id else { return }
            session.load(.restore(data))
            loaded()
        }
    }

    private func run(_ session: Session, action: @escaping (Login) async throws -> Void) {
        guard let login else { return }
        busy = true
        notice = nil
        job = Task {
            do {
                if login.expires_at <= Date().timeIntervalSince1970 + 90 {
                    try await remember(api.refresh(login))
                }
                guard let current = self.login else { return }
                try await action(current)
            } catch {
                guard !Task.isCancelled else { return }
                if case CloudError.expired = error {
                    signOut()
                    notice = "Sign in again to continue backing up your towns."
                    return
                }
                notice = downloading == nil
                    ? "Cloud saves unavailable. Your local towns are safe. Try Sync now when connected."
                    : "Couldn’t download this save. Check your connection and try again."
                schedule(session)
            }
            guard !Task.isCancelled else { return }
            downloading = nil
            busy = false
            if again {
                again = false
                sync(session)
            }
        }
    }

    func waitForSync() async {
        while busy { await job?.value }
    }
}
