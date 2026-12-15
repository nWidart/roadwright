import Foundation

struct BackupLink: Codable, Equatable {
    let owner: UUID
    var id = UUID()
    var revision = UUID()
    var uploaded = false
}

struct BackupDetails: Codable {
    let id: String
    let revision: String
    let title: String
    let people: UInt32
    let format: UInt32
    let build: String
}

struct TownUpload {
    let details: BackupDetails
    let body: Data

    init(slot: Slot, link: BackupLink, body: Data) throws {
        guard body.count <= 50 * 1024 * 1024 else { throw CloudError.tooLarge }
        struct Header: Decodable {
            let people: UInt32
            let game: String
        }
        let header = try JSONDecoder().decode(Header.self, from: body)
        guard let prefix = Data(base64Encoded: String(header.game.prefix(8))), prefix.count >= 4
        else { throw TownError.damaged }
        let format = prefix.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) }
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "dev"
        details = BackupDetails(
            id: link.id.uuidString.lowercased(), revision: link.revision.uuidString.lowercased(),
            title: slot.title, people: header.people, format: UInt32(littleEndian: format), build: "iOS \(version)")
        self.body = body
    }
}

struct CloudTown: Identifiable, Decodable {
    let path: String
    let saved_at: String
    let details: BackupDetails
    var id: String { path }

    func belongs(to owner: UUID) -> Bool {
        let parts = path.components(separatedBy: "/")
        return parts.count == 2 && parts[0] == owner.uuidString.lowercased()
            && parts[1].hasSuffix(".json") && UUID(uuidString: String(parts[1].dropLast(5))) != nil
    }

    static func obsolete(in rows: [CloudTown], for details: BackupDetails) -> [String] {
        rows.filter { $0.details.id == details.id && $0.details.format == details.format }
            .dropFirst(3).map(\.path)
    }
}

// The server lists revisions newest first. Renamed towns share a history,
// while two different towns can have the same title.
struct CloudGame: Identifiable {
    let latest: CloudTown
    var earlier: [CloudTown] = []
    var id: String { latest.details.id }

    static func group(_ rows: [CloudTown]) -> [CloudGame] {
        var index: [String: Int] = [:]
        var games: [CloudGame] = []
        for row in rows {
            if let i = index[row.details.id] {
                games[i].earlier.append(row)
            } else {
                index[row.details.id] = games.count
                games.append(CloudGame(latest: row))
            }
        }
        return games
    }
}
