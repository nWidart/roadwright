import type { Graphics } from 'pixi.js';
import type { Chip } from '../inspection/notes';
import { INK, NOISY, POLLUTED } from '../theme.ts';

// After the plot and score, build_preview gives losses in PenaltyKind order.
const SOURCES = 14;
const NEEDS = ['Shops', 'Work access', 'Town access', 'Workers', 'Supply'];

/** Air fades with distance. Noise stops at the dashed boundary. */
export function drawInfluences(preview: Graphics, site: Float32Array, pixel: number) {
  for (let i = SOURCES; i < site.length; i += 4) {
    const [x, y, air, noise] = site.subarray(i, i + 4);
    const distance = Math.hypot(x - site[0], y - site[1]);
    if (air > 0) {
      const alpha = distance < air ? 1 : 0.6;
      preview.circle(x, y, air).fill({ color: POLLUTED, alpha: alpha * 0.09 })
        .stroke({ color: INK, width: 4 * pixel, alpha: alpha * 0.7 });
      preview.circle(x, y, air).stroke({ color: POLLUTED, width: 2 * pixel, alpha });
    }
    if (noise > 0) {
      const alpha = distance <= noise ? 1 : 0.6;
      preview.circle(x, y, noise).fill({ color: NOISY, alpha: alpha * 0.07 });
      const count = Math.max(8, Math.min(120, Math.round(2 * Math.PI * noise / (12 * pixel))));
      const step = 2 * Math.PI / count;
      for (let j = 0; j < count; j++) {
        const a = step * j, b = a + step * 0.55;
        preview.moveTo(x + noise * Math.cos(a), y + noise * Math.sin(a))
          .lineTo(x + noise * Math.cos(b), y + noise * Math.sin(b));
      }
      preview.stroke({ color: NOISY, width: 2.5 * pixel, alpha, cap: 'round' });
    }
  }
}

function loss(cost: number) {
  return cost > 0 ? ` −${Math.round(cost * 100) || '<1'}` : '';
}

/** Even a building that isn't sensitive to pollution can be inside a circle. */
export function outlook(site: Float32Array, generated = false): Chip[] {
  const chips: Chip[] = [{ text: `Est. satisfaction ${Math.round(site[6] * 100)}%`, tone: 'score' }];
  let air = site[12] > 0, noise = site[13] > 0;
  for (let i = SOURCES; i < site.length; i += 4) {
    const d = Math.hypot(site[i] - site[0], site[i + 1] - site[1]);
    air ||= d < site[i + 2];
    noise ||= generated ? d < site[i + 3] : d <= site[i + 3] && site[i + 3] > 0;
  }
  if (air) chips.push({ text: 'Air pollution' + loss(site[12]), tone: 'air' });
  if (noise) chips.push({ text: (generated ? 'Est. noise' : 'Noise') + loss(site[13]), tone: 'noise' });
  NEEDS.forEach((name, i) => {
    if (site[7 + i] > 0) chips.push(name + loss(site[7 + i]));
  });
  return chips;
}
