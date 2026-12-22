// Write a picture as a PNG with nothing but Node.
import { crc32, deflateSync } from 'node:zlib';

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
}

/** The fewest bits a channel can lose for the picture to have at most 256
 *  colours, as a palette takes a quarter of the room. */
function palette(rgba) {
  for (let lost = 0; lost < 3; lost++) {
    const colours = new Map();
    const pixels = Buffer.alloc(rgba.length / 4);
    const keep = v => Math.min(255, Math.round(v / (1 << lost)) << lost);
    for (let i = 0; i < pixels.length && colours.size <= 256; i++) {
      const [r, g, b, a] = [0, 1, 2, 3].map(c => keep(rgba[4 * i + c]));
      const key = a ? ((r << 24) | (g << 16) | (b << 8) | a) >>> 0 : 0;
      if (!colours.has(key)) colours.set(key, colours.size);
      pixels[i] = colours.get(key);
    }
    if (colours.size <= 256) return { colours: [...colours.keys()], pixels };
  }
}

/** `rgba` holds four bytes a pixel, with the colour not multiplied by alpha. */
export function png(width, height, rgba) {
  const small = palette(rgba);
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  head[8] = 8;
  head[9] = small ? 3 : 6;
  const size = small ? 1 : 4;
  const pixels = small?.pixels ?? Buffer.from(rgba);
  const row = width * size;
  const lines = Buffer.alloc((row + 1) * height);
  for (let y = 0; y < height; y++) {
    const at = y * (row + 1);
    // A palette number says nothing about its neighbours. In full colour,
    // store the change from the pixel above.
    lines[at] = small || !y ? 0 : 2;
    for (let x = 0; x < row; x++) {
      lines[at + 1 + x] = pixels[y * row + x] - (lines[at] ? pixels[(y - 1) * row + x] : 0);
    }
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head),
    ...(small ? [
      chunk('PLTE', Buffer.from(small.colours.flatMap(c => [c >>> 24, (c >> 16) & 255, (c >> 8) & 255]))),
      chunk('tRNS', Buffer.from(small.colours.map(c => c & 255))),
    ] : []),
    chunk('IDAT', deflateSync(lines, { level: 9 })), chunk('IEND', Buffer.alloc(0)),
  ]);
}
