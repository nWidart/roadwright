// Keep materials in world metres. Camera motion changes only the projection
// and the pixel footprint used to fade details before they start to shimmer.
let orbitSource = """
#include <metal_stdlib>
using namespace metal;
struct Vertex { float4 point; float2 uv; uchar4 paint; uint style; };
struct Placement { float2 center, front, side; };
struct Vehicle { float4 pose; float2 heading; float4 tint; };
struct Pixel {
    float4 position [[position]];
    float3 color;
    float3 world;
    float2 uv;
    float width [[flat]];
    uint style [[flat]];
};

Pixel project(Vertex v, float4x4 camera, uint shadow) {
    float3 p = v.point.xyz;
    if (shadow) {
        p.xy += max(0.f, p.z) * float2(0.61, 0.35);
        p.z = 0.085;
    }
    return {camera * float4(p, 1), float3(v.paint.rgb) / 255.f, v.point.xyz, v.uv, v.point.w, v.style};
}

vertex Pixel townVertex(uint id [[vertex_id]], const device Vertex *vertices [[buffer(0)]],
                        constant float4x4 &camera [[buffer(1)]], constant uint &shadow [[buffer(3)]]) {
    return project(vertices[id], camera, shadow);
}

vertex Pixel lotVertex(uint id [[vertex_id]], uint row [[instance_id]],
                       const device Vertex *vertices [[buffer(0)]], constant float4x4 &camera [[buffer(1)]],
                       const device Placement *lots [[buffer(2)]], constant uint &shadow [[buffer(3)]]) {
    Vertex v = vertices[id];
    Placement lot = lots[row];
    v.point.xy = lot.center + v.point.x * lot.front + v.point.y * lot.side;
    return project(v, camera, shadow);
}

vertex Pixel carVertex(uint id [[vertex_id]], uint row [[instance_id]],
                       const device Vertex *vertices [[buffer(0)]], constant float4x4 &camera [[buffer(1)]],
                       const device Vehicle *cars [[buffer(2)]], constant uint &shadow [[buffer(3)]]) {
    Vertex v = vertices[id];
    Vehicle car = cars[row];
    float along = v.point.x;
    v.point.xy = car.pose.xy + car.heading * along + float2(-car.heading.y, car.heading.x) * v.point.y;
    v.point.z += 0.13 + max(0.f, car.pose.z + along * car.pose.w);
    Pixel out = project(v, camera, shadow);
    if (all(out.color > 0.6)) out.color *= car.tint.rgb;
    return out;
}

float hash(float2 p) {
    float3 q = fract(p.xyx * float3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise2(float2 p) {
    float2 i = floor(p), t = smoothstep(0.f, 1.f, fract(p));
    return mix(mix(hash(i), hash(i + float2(1,0)), t.x),
               mix(hash(i + float2(0,1)), hash(i + 1), t.x), t.y);
}

float3 meadow(float2 p, float3 base, float detail, bool field) {
    float broad = noise2(p * 0.009);
    float tufts = noise2(p * 0.086);
    float3 color = base + (broad - 0.5) * float3(0.15, 0.09, 0.075) + (tufts - 0.5) * 0.046;
    if (field) {
        float furrow = abs(fract(p.y * 0.1) - 0.5);
        color -= smoothstep(0.34f, 0.44f, furrow) * float3(0.068, 0.054, 0.036);
    }
    color = mix(base, color, 0.6f);
    if (detail > 0) {
        float2 cell = p * float2(0.32, 0.62);
        float seed = hash(floor(cell));
        float2 q = fract(cell) - 0.5 + float2(seed - 0.5, fract(seed * 13.f) - 0.5) * 0.45;
        float mark = 1.f - smoothstep(0.09f, 0.18f, length(q * float2(1,1.7)));
        color += detail * (mark * (seed - 0.4) * 0.24 + (hash(floor(p * 3.f)) - 0.5) * 0.027);
        if (!field && seed > 0.93 && tufts > 0.66)
            color = mix(color, float3(1, 0.96, 0.65), mark * detail);
    }
    return color;
}

float3 water(float2 p, float edge, float detail) {
    float swell = noise2(p * float2(0.057, 0.12));
    float bank = smoothstep(0.38f, 1.04f, edge + 0.15 * (swell - 0.5));
    float3 deep = mix(float3(0.14, 0.56, 0.8), float3(0.24, 0.73, 0.86), swell);
    float3 color = mix(deep, float3(0.51, 0.88, 0.84), bank);
    if (detail > 0) {
        float crest = noise2(p * float2(0.29, 1.64) + swell * 2.f);
        color += detail * (0.08 * (crest - 0.5) + smoothstep(0.79f, 0.9f, crest) * 0.24);
    }
    return color + 0.12 * smoothstep(0.96f, 1.f, edge);
}

float3 asphalt(Pixel in, float detail) {
    float2 p = in.world.xy;
    float shade = 0.04 + (noise2(p * 0.52) - 0.5) * 0.055;
    shade += (hash(floor(p * 6.f)) - 0.5) * 0.09 * detail;
    if (in.width > 3) {
        float edge = in.width - abs(in.uv.y);
        float lane = 2.f * in.width / round(2.f * in.width / 3.5f);
        float track = abs(abs(fract(edge / lane) - 0.5) * lane - 0.79);
        shade += 0.08 * (1.f - smoothstep(0.04f, 0.46f, track));
        shade += 0.2 * (1.f - smoothstep(0.14f, 0.5f, edge));
        float drain = abs(fmod(in.uv.x + (in.uv.y < 0 ? 0.f : 17.f), 34.f) - 14.f);
        if (in.color.r > 0.9 && edge < 0.58 && drain < 0.55)
            shade += detail * (0.47 + 0.32 * step(0.5f, fract(drain * 5.f)));
    }
    return mix(in.color, float3(0.13, 0.17, 0.26), shade);
}

fragment float4 paint(Pixel in [[stage_in]]) {
    float3 c = in.color;
    float2 p = in.world.xy;
    float zoom = 1.f / max(0.001f, length(dfdx(in.world)));
    float detail = smoothstep(1.7f, 7.f, zoom);
    switch (in.style) {
    case 1: case 2: {
        float2 uv = fract(in.uv);
        float2 size = in.style == 1 ? float2(0.23,0.25) : float2(0.46,0.38);
        float2 aa = max(fwidth(in.uv), 0.001f) * 0.5;
        float2 pane = 1.f - smoothstep(size - aa, size + aa, abs(uv - 0.5));
        float3 glass = in.style == 1 ? float3(0.19,0.31,0.41) : float3(0.16,0.45,0.65);
        glass += 0.11 * uv.y + 0.15 * smoothstep(0.59f, 0.66f, uv.y);
        c = mix(c, glass * (0.6 + c.g * 0.45), pane.x * pane.y * smoothstep(0.55f, 2.8f, zoom));
        break;
    }
    case 3: case 4: c = meadow(p, c, detail, in.style == 4); break;
    case 5: c = water(p, abs(in.uv.y) / in.width, detail); break;
    case 6: c = mix(c, asphalt(in, detail), smoothstep(1.2f, 4.f, zoom)); break;
    case 7: {
        float seam = abs(fract(in.uv.x / 2.4) - 0.5);
        if (in.uv.y < 0.3) c += 0.072;
        if (seam < 0.025 || abs(in.uv.y - 0.3) < 0.03) c *= 1.f - detail * 0.23;
        break;
    }
    case 8: c += (noise2(p * 0.24) - 0.5) * 0.08 + detail * (hash(floor(p * 4.f)) - 0.5) * 0.09; break;
    }
    return float4(c, 1);
}

fragment float4 shade(Pixel in [[stage_in]]) {
    if (in.world.z <= 0) discard_fragment();
    return float4(0.08, 0.15, 0.26, 0.24);
}
"""
