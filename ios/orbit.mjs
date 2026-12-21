// Bake the same local triangles the browser draws. The app supplies position,
// heading and paint at runtime. No Pixi renderer is needed on the build host.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { Faces } from '../app/src/map/faces.ts';
import { vehicleBody } from '../app/src/map/vehicle-body.ts';
import { drawBuildings } from '../app/src/map/buildings.ts';

/** The app lays no soft shade on the ground round its buildings: leave it
 *  out of the bake. */
class Baked extends Faces {
  contact() {}
}

function mesh({ vertices, paint, windows, indices }) {
  assert(vertices.length && vertices.length === paint.length && vertices.length === windows.length);
  assert(indices.length && indices.length % 3 === 0);
  assert(indices.every(i => Number.isInteger(i) && i >= 0 && i < vertices.length / 3));
  // The app draws only what the indices name: bake no other vertices.
  assert.equal(new Set(indices).size, vertices.length / 3, 'every vertex is drawn');
  assert([...vertices, ...paint, ...windows].every(Number.isFinite));
  const points = [];
  for (let i = 0; i < vertices.length; i += 3) {
    const [r, g, b] = paint.slice(i, i + 3).map(x => Math.round(x * 255));
    points.push(...vertices.slice(i, i + 3).map(x => Math.round(x * 1000) / 1000),
      (r << 16) | (g << 8) | b, ...windows.slice(i, i + 3));
  }
  return { points, indices };
}

function buildingMesh(plot, catalogue, seed) {
  const faces = new Baked();
  // Keep lot paint in drawing order below the walls. The web game's
  // second layer contains flat substitutes for the solid roofs.
  const ground = [];
  const polygons = [];
  const drives = {
    clear() {},
    poly(points) { polygons.push(points); },
    fill({ color }) {
      for (const points of polygons) {
        const corners = [];
        for (let i = 0; i < points.length; i += 2) corners.push([points[i], points[i + 1], -0.12]);
        ground.push({ color, corners });
      }
      polygons.length = 0;
    },
  };
  const flat = { clear() {}, poly() {}, fill() {} };
  // With no garden to take them, hedges and flower beds stay flat paint.
  const [layout] = drawBuildings(drives, flat, plot, catalogue, 0, { faces, ends: [], closed: new Set() }, [seed]);
  for (const { color, corners } of ground) faces.face(color, corners);
  return { ...mesh(faces), bays: layout.bays };
}

export function bakeOrbit(path, catalogue) {
  const lots = catalogue.map(({ width, depth }, model) => {
    const plot = new Float32Array([0, 0, 0, model, width, depth]);
    const variants = [], seeds = [];
    for (let seed = 0; seed < 8; seed++) {
      const data = buildingMesh(plot, catalogue, seed);
      const key = JSON.stringify(data);
      let index = variants.indexOf(key);
      if (index < 0) index = variants.push(key) - 1;
      seeds.push(index);
    }
    return { width, depth, seeds, variants: variants.map(value => JSON.parse(value)) };
  });
  const vehicles = [[4.5, 1.9], [6.5, 2.15], [10.5, 2.35], [10, 2.4]]
    .map(([length, width], kind) => mesh(vehicleBody(kind, length, width)));
  writeFileSync(path, JSON.stringify({ lots, vehicles }));
}
