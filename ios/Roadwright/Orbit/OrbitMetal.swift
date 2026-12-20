import Metal

private struct Geometry {
    let vertices, indices: MTLBuffer
    let count: Int

    init?(_ points: [OrbitVertex], _ triangles: [UInt32], device: MTLDevice) {
        count = triangles.count
        guard count > 0, !points.isEmpty,
              let vertices = device.makeBuffer(bytes: points, length: points.count * MemoryLayout<OrbitVertex>.stride),
              let indices = device.makeBuffer(bytes: triangles, length: count * MemoryLayout<UInt32>.stride)
        else { return nil }
        self.vertices = vertices
        self.indices = indices
    }

    func draw(_ encoder: MTLRenderCommandEncoder, instances: Int = 1, range: Range<Int>? = nil) {
        let span = range ?? 0..<count
        guard !span.isEmpty else { return }
        encoder.setVertexBuffer(vertices, offset: 0, index: 0)
        encoder.drawIndexedPrimitives(type: .triangle, indexCount: span.count, indexType: .uint32,
            indexBuffer: indices, indexBufferOffset: span.lowerBound * MemoryLayout<UInt32>.stride,
            instanceCount: instances)
    }
}

struct OrbitBuffers {
    fileprivate let town: Geometry
    let casters: [Range<Int>]
    let placements: MTLBuffer?
    let lots: [(model: Int, offset: Int, count: Int)]

    init?(_ mesh: OrbitMesh, device: MTLDevice) {
        guard let geometry = Geometry(mesh.vertices, mesh.indices, device: device) else { return nil }
        town = geometry
        casters = mesh.casters
        var rows = [OrbitArt.Placement]()
        var batches = [(Int, Int, Int)]()
        for (model, group) in mesh.lots.enumerated() where !group.isEmpty {
            batches.append((model, rows.count * MemoryLayout<OrbitArt.Placement>.stride, group.count))
            rows += group
        }
        lots = batches
        placements = rows.isEmpty ? nil : device.makeBuffer(bytes: rows,
            length: rows.count * MemoryLayout<OrbitArt.Placement>.stride)
        if !rows.isEmpty && placements == nil { return nil }
    }
}

final class OrbitMetal {
    let queue: MTLCommandQueue
    private let buildings, vehicles: [Geometry]

    private struct Pass {
        let town, lots, traffic: MTLRenderPipelineState
        let depth: MTLDepthStencilState
    }
    private let solid, shadow: Pass

    init?(device: MTLDevice, samples: Int = 1) throws {
        guard let art = OrbitArt.shared, let queue = device.makeCommandQueue() else { return nil }
        self.queue = queue
        let models = art.lots.flatMap(\.variants)
        buildings = models.compactMap { Geometry($0.vertices, $0.indices, device: device) }
        vehicles = art.vehicles.compactMap { Geometry($0.vertices, $0.indices, device: device) }
        guard buildings.count == models.count, vehicles.count == OrbitVehicle.models.count else { return nil }

        let library = try device.makeLibrary(source: orbitSource, options: nil)
        func pass(shadow: Bool) throws -> Pass? {
            func pipeline(_ vertex: String) throws -> MTLRenderPipelineState {
                let descriptor = MTLRenderPipelineDescriptor()
                descriptor.vertexFunction = library.makeFunction(name: vertex)
                descriptor.fragmentFunction = library.makeFunction(name: shadow ? "shade" : "paint")
                let color = descriptor.colorAttachments[0]!
                color.pixelFormat = .bgra8Unorm
                if shadow {
                    color.isBlendingEnabled = true
                    color.sourceRGBBlendFactor = .sourceAlpha
                    color.destinationRGBBlendFactor = .oneMinusSourceAlpha
                    color.destinationAlphaBlendFactor = .oneMinusSourceAlpha
                }
                descriptor.rasterSampleCount = samples
                descriptor.depthAttachmentPixelFormat = .depth32Float
                return try device.makeRenderPipelineState(descriptor: descriptor)
            }
            // All shadows have one depth. Strict comparison shades overlapping
            // leaves, roofs and bridge decks just once.
            let descriptor = MTLDepthStencilDescriptor()
            descriptor.depthCompareFunction = shadow ? .less : .lessEqual
            descriptor.isDepthWriteEnabled = true
            guard let depth = device.makeDepthStencilState(descriptor: descriptor) else { return nil }
            return try Pass(town: pipeline("townVertex"), lots: pipeline("lotVertex"),
                            traffic: pipeline("carVertex"), depth: depth)
        }
        guard let solid = try pass(shadow: false), let shadow = try pass(shadow: true) else { return nil }
        self.solid = solid
        self.shadow = shadow
    }

    func encode(_ encoder: MTLRenderCommandEncoder, camera: OrbitUniforms,
                map: OrbitBuffers, cars: MTLBuffer?, counts: [Int]) {
        var transform = camera.transform
        encoder.setVertexBytes(&transform, length: MemoryLayout.size(ofValue: transform), index: 1)
        func draw(_ pass: Pass, shadow: Bool) {
            var flag: UInt32 = shadow ? 1 : 0
            encoder.setVertexBytes(&flag, length: MemoryLayout<UInt32>.stride, index: 3)
            encoder.setDepthStencilState(pass.depth)
            encoder.setRenderPipelineState(pass.town)
            if shadow {
                for range in map.casters { map.town.draw(encoder, range: range) }
            } else {
                map.town.draw(encoder)
            }
            encoder.setRenderPipelineState(pass.lots)
            for batch in map.lots {
                encoder.setVertexBuffer(map.placements, offset: batch.offset, index: 2)
                buildings[batch.model].draw(encoder, instances: batch.count)
            }
            if let cars {
                encoder.setRenderPipelineState(pass.traffic)
                var offset = 0
                for (kind, count) in counts.enumerated() where count > 0 {
                    encoder.setVertexBuffer(cars, offset: offset, index: 2)
                    vehicles[kind].draw(encoder, instances: count)
                    offset += count * MemoryLayout<OrbitVehicle>.stride
                }
            }
        }
        draw(solid, shadow: false)
        draw(shadow, shadow: true)
        encoder.endEncoding()
    }
}
