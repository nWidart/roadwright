import Foundation

struct Camera: Codable, Equatable {
    var x: Double
    var y: Double
    var zoom: Double
}

enum TownError: LocalizedError {
    case damaged, newer, tooLarge, invalidName, duplicateName, changed
    var errorDescription: String? {
        switch self {
        case .damaged: "This town could not be opened. Check the original file."
        case .newer: "This town needs a newer version of Roadwright."
        case .invalidName: "Enter a town name up to 48 characters long."
        case .duplicateName: "Choose a name that isn’t already in Towns."
        case .changed: "This save is active or has changed. Check Towns and try again."
        case .tooLarge: "Choose a town file smaller than 64 MiB."
        }
    }
}

private enum MapName: Codable {
    case hamlet
    case seed(UInt32)

    // The save does not say which rules it plays by. The map does, as in
    // generatedPlay in the web game's towns/file.ts. Rust turns them off again
    // for a scenario or a town with all tools.
    var generated: Bool {
        if case .seed = self { true } else { false }
    }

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
    var name: String?
    var camera: Camera?
    private let map: MapName

    var mapTitle: String { startMap.title }

    var startMap: StartMap {
        switch map {
        case .seed(let seed): .seed(seed)
        case .hamlet: .classic(ClassicMap(rawValue: game.scenarioName()) ?? .hamlet)
        }
    }

    // The sandbox starts on the older layout of a seed, as on the web.
    init(start: StartMap, name: String, sandbox: Bool = false) throws {
        guard name.utf16.count <= Town.nameLimit else { throw TownError.invalidName }
        id = UUID()
        self.name = name
        switch start {
        case .seed(let seed):
            map = .seed(seed)
            game = sandbox ? Game(seed: seed) : Game.generated(seed: seed)
        case .classic(let choice):
            map = .hamlet
            guard let classic = classicTown(scenario: choice == .hamlet ? nil : choice.rawValue)
            else { throw TownError.damaged }
            game = classic
        }
    }

    static let nameLimit = 48

    init(id: UUID, data: Data) throws {
        guard data.count <= TownStore.limit else { throw TownError.tooLarge }
        guard let file = try? JSONDecoder().decode(TownFile.self, from: data),
            (file.name?.utf16.count ?? 0) <= Town.nameLimit,
            let bytes = Data(base64Encoded: file.game), bytes.count >= 4,
            bytes.base64EncodedString() == file.game
        else { throw TownError.damaged }
        let version = bytes.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) }
        guard UInt32(littleEndian: version) <= saveVersion() else { throw TownError.newer }
        guard
            let restored = openTown(
                bytes: bytes, people: file.people,
                designs: file.designs ?? [], boarding: file.boarding ?? [],
                generated: file.map.generated)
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
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let data = try encoder.encode(file)
        guard data.count <= TownStore.limit else { throw TownError.tooLarge }
        return data
    }
}

struct Slot: Identifiable, Codable, Equatable {
    let id: UUID
    var title: String
    let created: Date?
    let mapTitle: String?

    var backup: BackupLink?
    var revision: UUID?

    // Legacy slots use the slot ID as their filename.
    var file: UUID { revision ?? id }

    func pending(for owner: UUID) -> Bool {
        backup?.owner == owner && backup?.uploaded == false
    }

    var filename: String {
        title.replacingOccurrences(of: #"[^\p{L}\p{N} _-]"#, with: "_", options: .regularExpression)
    }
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

    func raw(_ id: UUID) throws -> Data {
        guard let slot = try slots().first(where: { $0.id == id }) else { throw TownError.damaged }
        return try Data(contentsOf: path(slot.file))
    }

    func open(_ id: UUID) throws -> Town {
        let town = try Town(id: id, data: raw(id))
        var all = try slots()
        guard let i = all.firstIndex(where: { $0.id == id }) else { throw TownError.changed }
        let selected = all.remove(at: i)
        try writeIndex([selected] + all)
        return town
    }

    func create(_ start: StartMap, name: String, owner: UUID? = nil) throws -> Town {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let title = trimmed.isEmpty ? start.suggestedName(in: try slots()) : trimmed
        let town = try Town(start: start, name: title)
        return try add(town.export(), owner: owner)
    }

    func add(_ data: Data, owner: UUID? = nil) throws -> Town {
        try insert(data, owner: owner, after: nil)
    }

    func practice(_ town: Town, name: String, freeBuild: Bool) throws -> Town {
        let title = try checkedName(name)
        let all = try slots()
        guard all.first?.id == town.id else { throw TownError.changed }
        guard !all.containsName(title) else { throw TownError.duplicateName }
        // Game is a reference. Reopen the bytes before changing the rules.
        var copy = try Town(id: UUID(), data: town.export())
        copy.name = title
        copy.game.unlockTools()
        copy.game.setFreeBuild(on: freeBuild)
        return try add(copy.export())
    }

    func saveCopy(_ town: Town, name: String, owner: UUID?) throws {
        var copy = town
        copy.name = try checkedName(name)
        _ = try insert(copy.export(), owner: owner, after: town.id)
    }

    // Write a readable file before publishing the slot. Copies go behind the active town.
    private func insert(_ data: Data, owner: UUID?, after current: UUID?) throws -> Town {
        let town = try Town(id: UUID(), data: data)
        var all = try slots()
        let name = town.name?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if let current {
            guard all.first?.id == current else { throw TownError.changed }
            guard !all.containsName(name) else { throw TownError.duplicateName }
        }
        let slot = Slot(
            id: town.id, title: name.isEmpty ? town.mapTitle : name,
            created: Date(), mapTitle: town.mapTitle, backup: owner.map { BackupLink(owner: $0) })
        all.insert(slot, at: current == nil ? 0 : 1)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: path(town.id), options: .atomic)
        do {
            try writeIndex(all)
        } catch {
            try? FileManager.default.removeItem(at: path(town.id))
            throw error
        }
        return town
    }

    func deleteLocal(_ slot: Slot) throws {
        var all = try slots()
        guard let i = all.dropFirst().firstIndex(of: slot), all.first?.id != slot.id else {
            throw TownError.changed
        }
        all.remove(at: i)
        guard !all.contains(where: { $0.file == slot.file }) else { throw TownError.damaged }
        // A failed index write must never leave a listed town without its file.
        try writeIndex(all)
        // Only unlink the file. A directory in its place must never be removed recursively.
        if unlink(path(slot.file).path) != 0 && errno != ENOENT {
            let error = POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
            all.insert(slot, at: i)
            try writeIndex(all)
            throw error
        }
    }

    private func checkedName(_ name: String) throws -> String {
        let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title.utf16.count <= Town.nameLimit else { throw TownError.invalidName }
        return title
    }

    func rename(_ town: Town, to name: String) throws -> Town {
        let title = try checkedName(name)
        var updated = town
        updated.name = title
        try save(updated, title: title)
        return updated
    }

    func save(_ town: Town, title: String? = nil) throws {
        var all = try slots()
        guard let i = all.firstIndex(where: { $0.id == town.id }) else { throw TownError.damaged }
        let prior = path(all[i].file)
        let data = try town.export()
        if all[i].backup == nil && title == nil {
            try data.write(to: prior, options: .atomic)
            return
        }
        if title == nil, (try? Data(contentsOf: prior)) == data { return }

        // Publish the revision and its upload state together, after writing the file.
        if let title { all[i].title = title }
        let revision = UUID()
        all[i].revision = revision
        all[i].backup?.revision = revision
        all[i].backup?.uploaded = false
        let next = path(all[i].file)
        try data.write(to: next, options: .atomic)
        do {
            try writeIndex(all)
        } catch {
            try? FileManager.default.removeItem(at: next)
            throw error
        }
        try? FileManager.default.removeItem(at: prior)
    }

    private func writeIndex(_ all: [Slot]) throws {
        try JSONEncoder().encode(all).write(to: index, options: .atomic)
    }

    func setBackup(_ id: UUID, owner: UUID, enabled: Bool) throws {
        var all = try slots()
        guard let i = all.firstIndex(where: { $0.id == id }) else { throw TownError.damaged }
        if enabled {
            guard all[i].backup == nil else { return }
            _ = try Town(id: id, data: raw(id))
            all[i].backup = BackupLink(owner: owner)
        } else {
            guard all[i].backup?.owner == owner else { return }
            all[i].backup = nil
        }
        try writeIndex(all)
    }

    func upload(_ slot: Slot, owner: UUID) throws -> TownUpload? {
        guard slot.pending(for: owner), try slots().contains(slot), let link = slot.backup else { return nil }
        return try TownUpload(slot: slot, link: link, body: Data(contentsOf: path(slot.file)))
    }

    func confirm(_ slot: Slot) throws {
        var all = try slots()
        guard let i = all.firstIndex(of: slot) else { return }
        all[i].backup?.uploaded = true
        try writeIndex(all)
    }
}
