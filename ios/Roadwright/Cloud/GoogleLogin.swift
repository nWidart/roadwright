import CryptoKit
import Foundation
import Security

struct GoogleLogin {
    static let scheme = Bundle.main.bundleIdentifier ?? "com.playroadwright.dev"
    static let callback = scheme + "://auth/callback"
    let verifier = SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) }.base64URL

    var url: URL {
        let hash = SHA256.hash(data: Data(verifier.utf8))
        return Supabase.root.appending(path: "auth/v1/authorize").appending(queryItems: [
            URLQueryItem(name: "provider", value: "google"),
            URLQueryItem(name: "redirect_to", value: Self.callback),
            URLQueryItem(name: "code_challenge", value: Data(hash).base64URL),
            URLQueryItem(name: "code_challenge_method", value: "s256"),
        ])
    }

    func code(_ url: URL) -> String? {
        guard var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        let items = parts.queryItems ?? []
        parts.query = nil
        let codes = items.filter { $0.name == "code" }
        guard parts.string == Self.callback, !items.contains(where: { $0.name == "error" }),
            codes.count == 1, let code = codes.first?.value, !code.isEmpty else { return nil }
        return code
    }
}

private extension Data {
    var base64URL: String {
        base64EncodedString().replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }
}

struct Login: Codable {
    struct User: Codable {
        let id: UUID
        let email: String?
    }
    let user: User
    let access_token: String
    let refresh_token: String
    let expires_at: TimeInterval
}

struct LoginStore {
    var read: () throws -> Login?
    var write: (Login?) throws -> Void

    enum ReadError: Error { case missingEntitlement, locked }

    static func decode(status: OSStatus, data: Data?) throws -> Login? {
        switch status {
        case errSecItemNotFound: return nil
        case errSecMissingEntitlement: throw ReadError.missingEntitlement
        case errSecInteractionNotAllowed: throw ReadError.locked
        case errSecSuccess:
            guard let data else { throw CloudError.keychain }
            return try JSONDecoder().decode(Login.self, from: data)
        default: throw CloudError.keychain
        }
    }

    static var keychain: LoginStore {
        let item: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "Roadwright.Supabase",
            kSecAttrAccount as String: Supabase.root.absoluteString,
        ]
        return LoginStore(read: {
            var query = item
            query[kSecReturnData as String] = true
            var value: CFTypeRef?
            let status = SecItemCopyMatching(query as CFDictionary, &value)
            return try decode(status: status, data: value as? Data)
        }, write: { login in
            guard let login else {
                let status = SecItemDelete(item as CFDictionary)
                guard status == errSecSuccess || status == errSecItemNotFound else { throw CloudError.keychain }
                return
            }
            let attributes: [String: Any] = [
                kSecValueData as String: try JSONEncoder().encode(login),
                kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            ]
            var status = SecItemUpdate(item as CFDictionary, attributes as CFDictionary)
            if status == errSecItemNotFound {
                status = SecItemAdd(item.merging(attributes) { _, value in value } as CFDictionary, nil)
            }
            guard status == errSecSuccess else { throw CloudError.keychain }
        })
    }
}
