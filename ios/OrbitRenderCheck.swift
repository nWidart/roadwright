import Foundation
import Metal

// Read a real Metal pixel at a crossing. The car is submitted last each
// time. A broken depth buffer would show it even below the bridge.
func checkOrbitDepth(_ snapshot: TownMap) {
    guard let device = MTLCreateSystemDefaultDevice() else {
        print("Skipping the Metal depth check because this host has no GPU.")
        return
    }
    let renderer = try! OrbitMetal(device: device)!
    var map = snapshot
    map.orbit = nil
    var deck = OrbitMesh(map)
    deck.face([SIMD3(-20, -10, 5), SIMD3(20, -10, 5), SIMD3(20, 10, 5), SIMD3(-20, 10, 5)],
              SIMD4(0, 0, 1, 1))
    let buffers = OrbitBuffers(deck, device: device)!
    let texture = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 64,
                                                           height: 64, mipmapped: false)
    texture.usage = .renderTarget
    texture.storageMode = .shared
    let color = device.makeTexture(descriptor: texture)!
    texture.pixelFormat = .depth32Float
    texture.storageMode = .private
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = color
    pass.colorAttachments[0].loadAction = .clear
    pass.colorAttachments[0].storeAction = .store
    pass.depthAttachment.texture = device.makeTexture(descriptor: texture)!
    pass.depthAttachment.loadAction = .clear
    pass.depthAttachment.clearDepth = 1
    let camera = OrbitCamera(camera: Camera(x: 0, y: 0, zoom: 4), angle: 0, elevation: 1.25)
    let uniforms = OrbitUniforms(camera, size: CGSize(width: 64, height: 64))
    func pixel(height: Float) -> SIMD4<UInt8> {
        // Move along the same viewing ray to keep the roof under the sample.
        let y = height / Float(tan(camera.elevation))
        var car = OrbitVehicle(pose: SIMD4(2.5, y, height, 0), heading: SIMD2(1, 0), kind: 0, tint: SIMD4(1, 0, 0, 1))
        let cars = device.makeBuffer(bytes: &car, length: MemoryLayout<OrbitVehicle>.stride)!
        let command = renderer.queue.makeCommandBuffer()!
        let encoder = command.makeRenderCommandEncoder(descriptor: pass)!
        renderer.encode(encoder, camera: uniforms, map: buffers, cars: cars, counts: [1, 0, 0, 0])
        command.commit()
        command.waitUntilCompleted()
        precondition(command.status == .completed)
        var sample = SIMD4<UInt8>.zero
        color.getBytes(&sample, bytesPerRow: 4, from: MTLRegionMake2D(32, 29, 1, 1), mipmapLevel: 0)
        return sample
    }
    // BGRA. The blue deck hides the car on the ground, then the red roof
    // covers the deck when the same car moves to level one.
    precondition(pixel(height: 0) == SIMD4(255, 0, 0, 255))
    precondition(pixel(height: 5) == SIMD4(0, 0, 255, 255))
}
