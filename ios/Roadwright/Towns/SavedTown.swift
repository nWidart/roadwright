import Foundation
import ImageIO

// "312 people · 48 KB", as in the list of the web.
func savedTownSummary(people: Int?, bytes: Int) -> String {
    let size = bytes < 1 << 20 ? "\((bytes + 1023) / 1024) KB" : String(format: "%.1f MB", Double(bytes) / Double(1 << 20))
    guard let people else { return "Unreadable save · " + size }
    return "\(people) \(people == 1 ? "person" : "people") · " + size
}

// A picture of a save stays in the Caches folder of this device. Its name
// has all that a row shows, so a town opens again only after it changed.
struct SavedPicture: Equatable {
    // Add one when the look of the map changes, to draw every picture again.
    static let art = 1

    let file: UUID
    let modified: Int
    let people: Int
    let art: Int

    var name: String { "\(file.uuidString)_\(modified)_\(people)_\(art).png" }

    init(file: UUID, modified: Int, people: Int, art: Int = SavedPicture.art) {
        self.file = file
        self.modified = modified
        self.people = people
        self.art = art
    }

    init?(name: String) {
        let parts = name.split(separator: ".")
        let fields = parts.first?.split(separator: "_") ?? []
        guard parts.count == 2, parts[1] == "png", fields.count == 4, let file = UUID(uuidString: String(fields[0])),
              let modified = Int(fields[1]), let people = Int(fields[2]), let art = Int(fields[3]) else { return nil }
        self.init(file: file, modified: modified, people: people, art: art)
    }
}

struct SavedTown {
    let summary: String
    // No picture for a save that does not open.
    let picture: Data?
}

extension TownStore {
    func file(_ slot: Slot) -> URL { directory.appendingPathComponent(slot.file.uuidString + ".json") }

    func bytes(_ slot: Slot) -> Int? {
        (try? file(slot).resourceValues(forKeys: [.fileSizeKey]))?.fileSize
    }
}

// Opens one save at a time, away from the game that is playing.
actor SavedTowns {
    private let store: TownStore
    private let folder: URL
    private let draw: @Sendable (MapPaths) -> Data?

    init(store: TownStore, folder: URL, draw: @escaping @Sendable (MapPaths) -> Data?) {
        self.store = store
        self.folder = folder
        self.draw = draw
    }

    private var pictures: [SavedPicture] {
        ((try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []).compactMap(SavedPicture.init(name:))
    }

    // Nil for a file that is no picture. A half picture would still open, so
    // look for the mark at the end of a whole one.
    private func open(_ picture: SavedPicture) -> Data? {
        guard let data = try? Data(contentsOf: folder.appendingPathComponent(picture.name)),
              data.suffix(8) == Data("IEND".utf8) + [0xae, 0x42, 0x60, 0x82],
              let image = CGImageSourceCreateWithData(data as CFData, nil),
              CGImageSourceCreateImageAtIndex(image, 0, nil) != nil else { return nil }
        return data
    }

    private func remove(_ picture: SavedPicture) {
        try? FileManager.default.removeItem(at: folder.appendingPathComponent(picture.name))
    }

    func read(_ slot: Slot) -> SavedTown? {
        guard !Task.isCancelled,
              let values = try? store.file(slot).resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey]),
              let bytes = values.fileSize, let date = values.contentModificationDate else { return nil }
        let modified = Int(date.timeIntervalSince1970 * 1000)
        let kept = pictures.filter { $0.file == slot.file }
        if let picture = kept.first(where: { $0.modified == modified && $0.art == SavedPicture.art }),
           let data = open(picture) {
            return SavedTown(summary: savedTownSummary(people: picture.people, bytes: bytes), picture: data)
        }
        guard let data = try? Data(contentsOf: store.file(slot)), let town = try? Town(id: slot.id, data: data) else {
            kept.forEach(remove)
            return SavedTown(summary: savedTownSummary(people: nil, bytes: bytes), picture: nil)
        }
        let people = Int(town.game.advance(steps: 0).people)
        let picture = draw(MapPaths(town.game.map()))
        if let picture {
            let name = SavedPicture(file: slot.file, modified: modified, people: people).name
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            // The old picture goes only once the new one is whole.
            if (try? picture.write(to: folder.appendingPathComponent(name), options: .atomic)) != nil {
                kept.filter { $0.name != name }.forEach(remove)
            }
        }
        return SavedTown(summary: savedTownSummary(people: people, bytes: bytes), picture: picture)
    }

    // Forget the pictures of towns that left this device.
    func clean(_ slots: [Slot]) {
        let files = Set(slots.map(\.file))
        pictures.filter { !files.contains($0.file) }.forEach(remove)
    }
}
