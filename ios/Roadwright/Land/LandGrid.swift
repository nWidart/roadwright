import SwiftUI

// The preview uses the same world coordinates as the main map. Keep each
// button a full tile wide, even when its plus sign is small. With `scouting`,
// every tile next to the town can be chosen, also without a token, and the
// tiles have the names that Rust writes on the card. A tile in `swaps` can go
// back for the chosen one.
struct LandGrid: View {
    let map: MapPaths
    @Binding var selection: LandTile?
    let projection: OrbitAreaGrid?
    var scouting = false
    var swaps = Set<LandTile>()

    var body: some View {
        if let projection {
            GeometryReader { geo in
                // Project the whole grid so the terrain and button hit regions stay together.
                grid.frame(width: geo.size.width, height: geo.size.width)
                    .transformEffect(projection.transform(width: geo.size.width))
            }
            .aspectRatio(1 / projection.squash, contentMode: .fit)
        } else {
            grid
        }
    }

    private var grid: some View {
        let info = map.snapshot.tiles
        let radius = Int32(info[4])
        let owned = LandTile.tiles(map.snapshot.unlocked)
        let neighbours = LandTile.tiles(map.snapshot.unlockable)
        return VStack(spacing: 0) {
            ForEach(-radius...radius, id: \.self) { y in
                HStack(spacing: 0) {
                    ForEach(-radius...radius, id: \.self) { x in
                        let tile = LandTile(x: x, y: y)
                        cell(tile, radius: radius, owned: owned.contains(tile), adjacent: neighbours.contains(tile))
                    }
                }
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .background(terrain)
        .clipShape(RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(ink.opacity(0.35), lineWidth: 1))
    }

    private func cell(_ tile: LandTile, radius: Int32, owned: Bool, adjacent: Bool) -> some View {
        let available = adjacent && (scouting || map.tileTokens > 0)
        let selected = available && selection == tile
        return Button {
            selection = selected ? nil : tile
        } label: {
            ZStack {
                Rectangle().fill(ink.opacity(owned ? 0 : adjacent ? 0.12 : 0.52))
                Rectangle().strokeBorder(.white.opacity(0.55), lineWidth: 1)
                if selected {
                    Rectangle().strokeBorder(sun, lineWidth: 4)
                }
                VStack(spacing: 2) {
                    if available {
                        Image(systemName: selected ? "checkmark" : "plus")
                            .font(.subheadline.bold()).frame(width: 30, height: 30)
                            .background(selected ? sun : paper, in: Circle())
                    } else if adjacent {
                        Image(systemName: "lock.fill").font(.caption).opacity(0.65)
                    }
                    if scouting && (adjacent || owned) { label(tile) }
                }
                .dynamicTypeSize(...DynamicTypeSize.large)
                // Keep the glyphs upright and circular after the grid tilts.
                .scaleEffect(x: 1, y: 1 / (projection?.squash ?? 1))
                .rotationEffect(.radians(-(projection?.angle ?? 0)))
            }
            .contentShape(Rectangle())
        }
        // The plain style would fade the names of the tiles that cannot be chosen.
        .buttonStyle(CardPress())
        .disabled(!available)
        .accessibilityLabel("Tile \(scouting ? tile.coordinates : tile.name(radius: radius))")
        .accessibilityValue(swaps.contains(tile) ? "Owned, can be exchanged"
            : owned ? "Owned" : available ? "Available" : "Locked")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    // VoiceOver reads the name with the button.
    private func label(_ tile: LandTile) -> some View {
        Text("\(tile.x), \(tile.y)").font(.system(size: 10, weight: .bold)).lineLimit(1).fixedSize()
            .padding(.horizontal, 4)
            .background(swaps.contains(tile) ? sun : paper.opacity(0.72), in: RoundedRectangle(cornerRadius: 6))
    }

    private var terrain: some View {
        Canvas { context, size in
            let info = map.snapshot.tiles
            let scale = size.width / CGFloat(info[3] * (2 * info[4] + 1))
            context.translateBy(x: size.width / 2, y: size.height / 2)
            context.scaleBy(x: scale, y: scale)
            context.translateBy(x: -CGFloat(info[1]), y: -CGFloat(info[2]))
            let water = Color(uiColor: paint(0x74c7ec))
            for (kind, width, path) in map.terrain {
                if kind == 2 {
                    context.stroke(Path(path), with: .color(water), lineWidth: max(width, 2 / scale))
                } else {
                    let color = kind == 3 ? Color.green : kind == 1 ? Color.gray : water
                    context.fill(Path(path), with: .color(color))
                }
            }
            for road in map.roads {
                context.stroke(Path(road.path), with: .color(ink), lineWidth: max(road.width, 1.5 / scale))
            }
        }
        .background(Color(uiColor: paint(0xa8d672)))
    }
}
