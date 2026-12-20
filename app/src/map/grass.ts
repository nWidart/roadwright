import { Texture, TilingSprite } from 'pixi.js';
import { noise } from './draw';

// Paint the small marks once. Mipmaps blend them into the grass at town scale.
const SIDE = 256;
const SCALE = 4;

function meadowTexture() {
  const tile = document.createElement('canvas');
  tile.width = tile.height = SIDE * SCALE;
  const pen = tile.getContext('2d')!;
  pen.scale(SCALE, SCALE);

  for (let i = 0; i < 360; i++) {
    const seed = i * 64;
    const cx = noise(seed) * SIDE, cy = noise(seed + 1) * SIDE;
    const flowers = noise(seed + 2) < 0.09;
    const count = 2 + Math.floor(noise(seed + 3) * 7);
    for (let j = 0; j < count; j++) {
      const k = seed + 4 + j * 5;
      const x = (cx + 14 * noise(k)) % SIDE, y = (cy + 8 * noise(k + 1)) % SIDE;
      const r = 0.4 + noise(k + 2);
      // Repeat marks that cross the seam on the opposite edge.
      for (const dx of [0, x < 3 ? SIDE : -SIDE]) {
        if (dx && x >= 3 && x <= SIDE - 3) continue;
        for (const dy of [0, y < 3 ? SIDE : -SIDE]) {
          if (dy && y >= 3 && y <= SIDE - 3) continue;
          pen.save();
          pen.translate(x + dx, y + dy);
          pen.scale(r, r);
          pen.fillStyle = noise(k + 3) < 0.5 ? '#548d433d' : '#f5f69e66';
          pen.beginPath();
          if (j === 0 || flowers) {
            pen.moveTo(-1.3, -0.65);
            pen.lineTo(-0.25, -0.16);
            pen.lineTo(0, -1.32);
            pen.lineTo(0.35, -0.2);
            pen.lineTo(1.25, -0.82);
            pen.lineTo(0.45, 0.2);
            pen.lineTo(-0.55, 0.2);
          } else {
            pen.ellipse(0, 0, 0.9, 0.29, -0.15, 0, Math.PI * 2);
          }
          pen.fill();
          if (flowers) {
            pen.fillStyle = noise(seed + 3) < 0.5 ? '#fffbe3' : '#ffdc69';
            pen.beginPath();
            pen.arc(0, -0.9, 0.45, 0, Math.PI * 2);
            pen.fill();
          }
          pen.restore();
        }
      }
    }
  }
  const texture = Texture.from(tile);
  texture.source.autoGenerateMipmaps = true;
  return texture;
}

let texture: Texture | undefined;

export function meadow() {
  // Cover even the outermost tiles, including maps with no trees.
  const grass = new TilingSprite({ texture: texture ??= meadowTexture(), width: 8192, height: 8192 });
  grass.position.set(-4096);
  grass.tileScale.set(1 / SCALE);
  return grass;
}
