import Metal

// Compile once per exploration session. Using Metal's runtime library keeps
// the optional prototype buildable without the separate Metal toolchain.
private let orbitSource = """
#include <metal_stdlib>
using namespace metal;
struct Vertex { float3 position; float4 color; };
struct Vehicle { float4 pose, body, tint; };
struct Pixel { float4 position [[position]]; float4 color; };

vertex Pixel townVertex(uint id [[vertex_id]], const device Vertex *vertices [[buffer(0)]],
                        constant float4x4 &camera [[buffer(1)]]) {
    return {camera * float4(vertices[id].position, 1), vertices[id].color};
}

// Five faces of a unit box. The low bit selects the nose, the next
// selects the side and the third selects the roof.
constant ushort corners[] = {
    0,1,5, 0,5,4, 1,3,7, 1,7,5, 3,2,6, 3,6,7, 2,0,4, 2,4,6, 4,5,7, 4,7,6
};
vertex Pixel carVertex(uint id [[vertex_id]], uint row [[instance_id]],
                       const device Vehicle *cars [[buffer(0)]],
                       constant float4x4 &camera [[buffer(1)]]) {
    Vehicle car = cars[row];
    ushort corner = corners[id];
    float along = (corner & 1) ? 0 : -car.body.z;
    float across = (corner & 2 ? 0.5 : -0.5) * car.body.w;
    float2 xy = car.pose.xy + car.body.xy * along + float2(-car.body.y, car.body.x) * across;
    float height = max(0.0f, car.pose.z + along * car.pose.w) + 0.18;
    if (corner & 4) height += car.body.z > 6 ? 2.8 : 1.5;
    float shade = id >= 24 ? 1.0 : (id / 6) % 2 == 0 ? 0.60 : 0.74;
    return {camera * float4(xy, height, 1), float4(car.tint.rgb * shade, 1)};
}
fragment float4 paint(Pixel in [[stage_in]]) { return in.color; }
"""

struct OrbitBuffers {
    let vertices: MTLBuffer
    let indices: MTLBuffer
    let count: Int

    init?(_ mesh: OrbitMesh, device: MTLDevice) {
        count = mesh.indices.count
        guard count > 0, !mesh.vertices.isEmpty,
              let vertices = device.makeBuffer(bytes: mesh.vertices,
                  length: mesh.vertices.count * MemoryLayout<OrbitVertex>.stride),
              let indices = device.makeBuffer(bytes: mesh.indices,
                  length: count * MemoryLayout<UInt32>.stride) else { return nil }
        self.vertices = vertices
        self.indices = indices
    }
}

final class OrbitMetal {
    let queue: MTLCommandQueue
    private let town: MTLRenderPipelineState
    private let traffic: MTLRenderPipelineState
    private let depth: MTLDepthStencilState

    init?(device: MTLDevice) throws {
        let library = try device.makeLibrary(source: orbitSource, options: nil)
        func pipeline(_ vertex: String) throws -> MTLRenderPipelineState {
            let descriptor = MTLRenderPipelineDescriptor()
            descriptor.vertexFunction = library.makeFunction(name: vertex)
            descriptor.fragmentFunction = library.makeFunction(name: "paint")
            descriptor.colorAttachments[0].pixelFormat = .bgra8Unorm
            descriptor.depthAttachmentPixelFormat = .depth32Float
            return try device.makeRenderPipelineState(descriptor: descriptor)
        }
        let descriptor = MTLDepthStencilDescriptor()
        descriptor.depthCompareFunction = .lessEqual
        descriptor.isDepthWriteEnabled = true
        guard let queue = device.makeCommandQueue(), let depth = device.makeDepthStencilState(descriptor: descriptor)
        else { return nil }
        self.queue = queue
        self.depth = depth
        town = try pipeline("townVertex")
        traffic = try pipeline("carVertex")
    }

    func encode(_ encoder: MTLRenderCommandEncoder, camera: OrbitUniforms,
                map: OrbitBuffers, cars: MTLBuffer?, count: Int) {
        var transform = camera.transform
        encoder.setDepthStencilState(depth)
        encoder.setVertexBytes(&transform, length: MemoryLayout.size(ofValue: transform), index: 1)
        encoder.setRenderPipelineState(town)
        encoder.setVertexBuffer(map.vertices, offset: 0, index: 0)
        encoder.drawIndexedPrimitives(type: .triangle, indexCount: map.count,
                                      indexType: .uint32, indexBuffer: map.indices, indexBufferOffset: 0)
        if let cars, count > 0 {
            encoder.setRenderPipelineState(traffic)
            encoder.setVertexBuffer(cars, offset: 0, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 30, instanceCount: count)
        }
        encoder.endEncoding()
    }
}
