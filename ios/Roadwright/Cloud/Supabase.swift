import Foundation

enum CloudError: Error {
    case login, expired, keychain, unavailable, tooLarge
}

struct Supabase {
    // The same public project and publishable key as the web game.
    static let root = URL(string: "https://ienrycujfilsxgwsejfk.supabase.co")!
    private static let key = "sb_publishable_762l_zQMqN_7jiq4lOEiVw_ijI9gqDU"
    private static let session = URLSession(configuration: .ephemeral)
    var send: (URLRequest) async throws -> (Data, URLResponse) = { try await session.data(for: $0) }

    @discardableResult
    private func request(
        _ path: String, _ login: Login? = nil, method: String = "POST", body: Data? = nil,
        metadata: BackupDetails? = nil
    ) async throws -> Data {
        try Task.checkCancellation()
        var request = URLRequest(url: URL(string: path, relativeTo: Self.root)!.absoluteURL, timeoutInterval: 45)
        request.httpMethod = method
        request.httpBody = body
        request.setValue(Self.key, forHTTPHeaderField: "apikey")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let login { request.setValue("Bearer " + login.access_token, forHTTPHeaderField: "Authorization") }
        if let metadata {
            request.setValue("false", forHTTPHeaderField: "x-upsert")
            request.setValue(try JSONEncoder().encode(metadata).base64EncodedString(), forHTTPHeaderField: "x-metadata")
        }
        let (data, response) = try await send(request)
        try Task.checkCancellation()
        guard let status = (response as? HTTPURLResponse)?.statusCode else { throw CloudError.unavailable }
        if status == 401 || (status == 400 && path.hasSuffix("grant_type=refresh_token")) {
            throw CloudError.expired
        }
        guard (200..<300).contains(status) else { throw CloudError.unavailable }
        return data
    }

    func exchange(_ login: GoogleLogin, code: String) async throws -> Login {
        let body = try JSONEncoder().encode(["auth_code": code, "code_verifier": login.verifier])
        let data = try await request("auth/v1/token?grant_type=pkce", body: body)
        return try JSONDecoder().decode(Login.self, from: data)
    }

    func refresh(_ login: Login) async throws -> Login {
        let body = try JSONEncoder().encode(["refresh_token": login.refresh_token])
        let data = try await request("auth/v1/token?grant_type=refresh_token", body: body)
        let next = try JSONDecoder().decode(Login.self, from: data)
        guard next.user.id == login.user.id else { throw CloudError.expired }
        return next
    }

    func signOut(_ login: Login) async throws {
        try await request("auth/v1/logout?scope=local", login)
    }

    func history(_ login: Login) async throws -> [CloudTown] {
        let data = try await request("rest/v1/rpc/town_backups", login, body: Data("{}".utf8))
        // A missing or malformed metadata row must not hide every other backup.
        let rows = try JSONDecoder().decode([HistoryRow].self, from: data)
        return rows.compactMap(\.town).filter { $0.belongs(to: login.user.id) }
    }

    private struct HistoryRow: Decodable {
        let town: CloudTown?
        init(from decoder: Decoder) throws { town = try? CloudTown(from: decoder) }
    }

    func upload(_ town: TownUpload, login: Login) async throws {
        let path = login.user.id.uuidString.lowercased() + "/" + UUID().uuidString.lowercased() + ".json"
        try await request("storage/v1/object/towns/" + path, login, body: town.body, metadata: town.details)
    }

    func download(_ town: CloudTown, login: Login) async throws -> Data {
        guard town.belongs(to: login.user.id) else { throw CloudError.unavailable }
        return try await request("storage/v1/object/authenticated/towns/" + town.path, login, method: "GET")
    }

    func prune(_ paths: [String], login: Login) async throws {
        let body = try JSONEncoder().encode(["prefixes": paths])
        try await request("storage/v1/object/towns", login, method: "DELETE", body: body)
    }
}
