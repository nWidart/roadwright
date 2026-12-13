import Foundation

struct Camera: Codable, Equatable {
    var x: Double
    var y: Double
    var zoom: Double
}

enum TownError: LocalizedError {
    case damaged, newer, tooLarge
    var errorDescription: String? {
        switch self {
        case .damaged: "This town could not be opened. Check the original file."
        case .newer: "This town needs a newer version of Roadwright."
        case .tooLarge: "Choose a town file smaller than 64 MiB."
        }
    }
}

private enum MapName: Codable {
    case hamlet
    case seed(UInt32)

    init(from decoder: Decoder) throws {
        let value = try decoder.singleValueContainer()
        if (try? value.decode(String.self)) == "hamlet" {
            self = .hamlet
        } else {
            self = .seed(try value.decode(UInt32.self))
        }
    }

    func encode(to encoder: Encoder) throws {
        var value = encoder.singleValueContainer()
        switch self {
        case .hamlet: try value.encode("hamlet")
        case .seed(let seed): try value.encode(seed)
        }
    }
}

// Use an explicit null when the web game should fit the town to the screen.
private enum Viewport: Codable {
    case fit
    case placed(Camera)

    init(from decoder: Decoder) throws {
        let value = try decoder.singleValueContainer()
        if value.decodeNil() {
            self = .fit
        } else {
            let camera = try value.decode(Camera.self)
            guard camera.zoom > 0 else { throw TownError.damaged }
            self = .placed(camera)
        }
    }

    func encode(to encoder: Encoder) throws {
        var value = encoder.singleValueContainer()
        switch self {
        case .fit: try value.encodeNil()
        case .placed(let camera): try value.encode(camera)
        }
    }
}

private struct TownFile: Codable {
    let map: MapName
    let camera: Viewport
    let name: String?
    let people: UInt32
    let designs: [Int32]?
    let boarding: [UInt32]?
    let game: String
}

struct Town {
    let id: UUID
    let game: Game
    let name: String?
    var camera: Camera?
    private let map: MapName

    init(id: UUID, data: Data) throws {
        guard data.count <= TownStore.limit else { throw TownError.tooLarge }
        guard let file = try? JSONDecoder().decode(TownFile.self, from: data),
            (file.name?.utf16.count ?? 0) <= 48,
            let bytes = Data(base64Encoded: file.game), bytes.count >= 4,
            bytes.base64EncodedString() == file.game
        else { throw TownError.damaged }
        let version = bytes.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) }
        guard UInt32(littleEndian: version) <= saveVersion() else { throw TownError.newer }
        guard
            let restored = openTown(
                bytes: bytes, people: file.people,
                designs: file.designs ?? [], boarding: file.boarding ?? [])
        else { throw TownError.damaged }
        self.id = id
        game = restored
        name = file.name
        map = file.map
        if case .placed(let camera) = file.camera { self.camera = camera }
    }

    func export() throws -> Data {
        let file = TownFile(
            map: map, camera: camera.map(Viewport.placed) ?? .fit, name: name,
            people: game.advance(steps: 0).people, designs: game.designs(),
            boarding: game.boarding(), game: game.save().base64EncodedString())
        let encoder = JSONEncoder()
        encoder.outputFormatting = .withoutEscapingSlashes
        let data = try encoder.encode(file)
        guard data.count <= TownStore.limit else { throw TownError.tooLarge }
        return data
    }
}

struct Slot: Identifiable, Codable {
    let id: UUID
    let title: String
    let created: Date?
}

struct TownStore {
    static let limit = 64 * 1024 * 1024
    let directory: URL
    private var index: URL { directory.appendingPathComponent("towns.json") }
    private func path(_ id: UUID) -> URL { directory.appendingPathComponent(id.uuidString + ".json") }

    func slots() throws -> [Slot] {
        guard FileManager.default.fileExists(atPath: index.path) else { return [] }
        return try JSONDecoder().decode([Slot].self, from: Data(contentsOf: index))
    }

    func resume() throws -> Town? {
        guard let first = try slots().first else { return nil }
        return try Town(id: first.id, data: raw(first.id))
    }

    func raw(_ id: UUID) throws -> Data { try Data(contentsOf: path(id)) }

    func open(_ id: UUID) throws -> Town {
        let town = try Town(id: id, data: raw(id))
        try select(town)
        return town
    }

    func add(_ data: Data) throws -> Town {
        let town = try Town(id: UUID(), data: data)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: path(town.id), options: .atomic)
        try select(town)
        return town
    }

    // Only make a slot active after its game is complete and readable.
    private func select(_ town: Town) throws {
        let all = try slots()
        let others = all.filter { $0.id != town.id }
        let slot =
            all.first { $0.id == town.id }
            ?? Slot(id: town.id, title: town.name ?? "Imported town", created: Date())
        try JSONEncoder().encode([slot] + others).write(to: index, options: .atomic)
    }

    func save(_ town: Town) throws {
        try town.export().write(to: path(town.id), options: .atomic)
    }
}
