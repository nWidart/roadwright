import Foundation

// Exercise the real request builder and the disk queue with no account or network.
actor CloudServer {
    let owner = UUID()
    private var objects: [String: Data] = [:]
    private var rows: [[String: Any]] = []
    private var interrupted = false
    private var posts = 0
    private var failDownload = false

    private var offline = false
    func setOffline(_ value: Bool) { offline = value }

    func interruptNextUpload() { interrupted = true }
    func failNextDownload() { failDownload = true }
    func uploadCount() -> Int { posts }

    func respond(_ request: URLRequest) throws -> (Data, URLResponse) {
        if offline { throw URLError(.notConnectedToInternet) }
        let url = request.url!
        precondition(url.host == Supabase.root.host)
        precondition(request.value(forHTTPHeaderField: "apikey")?.hasPrefix("sb_publishable_") == true)
        let path = url.path
        let prefix = owner.uuidString.lowercased() + "/"
        let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!
        func json(_ data: Any) throws -> (Data, URLResponse) {
            (try JSONSerialization.data(withJSONObject: data), response)
        }
        if path == "/auth/v1/token" {
            let exchange = url.query == "grant_type=pkce"
            let fields = try JSONDecoder().decode([String: String].self, from: request.httpBody!)
            if exchange {
                precondition(fields["auth_code"] == "example" && fields["code_verifier"]?.count == 43)
            } else {
                precondition(url.query == "grant_type=refresh_token" && fields["refresh_token"] == "first")
            }
            return try json([
                "user": ["id": owner.uuidString, "email": "player@example.com"],
                "access_token": exchange ? "expired" : "valid",
                "refresh_token": exchange ? "first" : "rotated",
                "expires_at": exchange ? 1 : Date().timeIntervalSince1970 + 3600,
            ])
        }
        precondition(request.value(forHTTPHeaderField: "Authorization") == "Bearer valid")
        if path == "/auth/v1/logout" {
            precondition(url.query == "scope=local")
            return try json([:])
        }
        if path == "/rest/v1/rpc/town_backups" {
            return try json(rows + [["details": NSNull()], ["path": UUID().uuidString + "/wrong.json"]])
        }
        if request.httpMethod == "GET" {
            if failDownload {
                failDownload = false
                throw URLError(.networkConnectionLost)
            }
            let base = "/storage/v1/object/authenticated/towns/"
            precondition(path.hasPrefix(base + prefix))
            return (objects[String(path.dropFirst(base.count))]!, response)
        }
        if request.httpMethod == "DELETE" {
            precondition(path == "/storage/v1/object/towns")
            let paths = try JSONDecoder().decode([String: [String]].self, from: request.httpBody!)["prefixes"]!
            for path in paths {
                precondition(path.hasPrefix(prefix))
                objects[path] = nil
                rows.removeAll { $0["path"] as? String == path }
            }
            return try json([])
        }
        let base = "/storage/v1/object/towns/"
        precondition(path.hasPrefix(base + prefix) && request.httpMethod == "POST")
        precondition(request.value(forHTTPHeaderField: "x-upsert") == "false")
        precondition(request.value(forHTTPHeaderField: "Content-Type") == "application/json")
        let key = String(path.dropFirst(base.count))
        let metadata = Data(base64Encoded: request.value(forHTTPHeaderField: "x-metadata")!)!
        precondition(objects[key] == nil)
        objects[key] = request.httpBody!
        rows.insert(["path": key, "saved_at": "2026-03-19T13:29:11.111+00:00",
                     "details": try JSONSerialization.jsonObject(with: metadata)], at: 0)
        posts += 1
        if interrupted {
            interrupted = false
            throw URLError(.networkConnectionLost)
        }
        return try json(["Key": key])
    }
}
