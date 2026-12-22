import SwiftUI

extension SavedTowns {
    @MainActor static func library(_ session: Session) -> SavedTowns {
        SavedTowns(store: session.store, folder: URL.cachesDirectory.appendingPathComponent("TownPictures")) { map in
            autoreleasepool { map.picture().flatMap { UIImage(cgImage: $0).pngData() } }
        }
    }
}

struct TownPicture: View {
    let image: UIImage?
    var missing = false
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let large = typeSize.isAccessibilitySize
        ZStack {
            Color(MapArtwork.grass)
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
            } else if missing {
                Image(systemName: "questionmark").font(.title2.bold())
            }
        }
        .frame(width: large ? 224 : 84, height: large ? 144 : 54)
        .clipShape(RoundedRectangle(cornerRadius: 10))
        .accessibilityHidden(true)
    }
}

// The words go under the picture when they are very large.
struct BesidePicture<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10)) : AnyLayout(HStackLayout(spacing: 12))
        layout { content }
    }
}

// The picture, the title and what the file holds.
struct SavedTownLabel<Title: View>: View {
    let slot: Slot
    let towns: SavedTowns
    @ViewBuilder let title: Title
    @State private var details: SavedTown?
    @State private var picture: UIImage?

    var body: some View {
        BesidePicture {
            TownPicture(image: picture, missing: details != nil && details?.picture == nil)
            VStack(alignment: .leading, spacing: 4) {
                title
                if let details { Text(details.summary).font(.subheadline).monospacedDigit() }
            }
            .multilineTextAlignment(.leading)
        }
        .task(id: slot.file) {
            let town = await towns.read(slot)
            picture = town?.picture.flatMap(UIImage.init(data:))
            details = town
        }
    }
}

// The town that is open is already in memory, so only its size needs the file.
struct ActiveTownPicture: View {
    let map: MapPaths
    @State private var picture: UIImage?

    var body: some View {
        TownPicture(image: picture)
            .task(id: ObjectIdentifier(map)) {
                while !Task.isCancelled {
                    if let image = await Task.detached(priority: .utility, operation: { map.picture() }).value {
                        picture = UIImage(cgImage: image)
                        return
                    }
                    // The town moved on. Its next map is on the way, unless
                    // the change was too small to need one.
                    try? await Task.sleep(for: .seconds(0.3))
                }
            }
    }
}
