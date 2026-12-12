// Large map tiles: draws the unlocked boundary, dims locked neighbouring
// tiles so players can scout terrain features (mountains, fertile meadows,
// rivers), and places clickable "+" unlock buttons when tile mode is open.

import { Container, Graphics } from 'pixi.js';
import { element } from '../dom';
import type { Sim } from '../pkg/sim_wasm.js';
import { INK } from '../theme';
import { tileBorder } from './tile-border';

export interface TileGridInfo {
  enabled: boolean;
  originX: number;
  originY: number;
  size: number;
  radius: number;
  tokens: number;
}

export class TileLayer {
  readonly layer = new Container();
  private shade = new Graphics();
  private border = new Graphics();
  private buttons = new Map<string, HTMLButtonElement>();
  private open = false;
  private lastKey = '';

  constructor(
    private sim: Sim,
    private host: HTMLElement,
    private onUnlock: (tx: number, ty: number) => void,
  ) {
    this.layer.addChild(this.shade, this.border);
  }

  isOpen(): boolean {
    return this.open;
  }

  setOpen(open: boolean) {
    this.open = open;
    this.lastKey = '';
    this.draw();
  }

  info(): TileGridInfo {
    const raw = this.sim.tile_info();
    return {
      enabled: raw[0] > 0.5,
      originX: raw[1] ?? 0,
      originY: raw[2] ?? 0,
      size: raw[3] ?? 520,
      radius: raw[4] ?? 2,
      tokens: Math.round(raw[5] ?? 0),
    };
  }

  draw() {
    const info = this.info();
    const unlocked = this.sim.unlocked_tiles();
    const unlockable = this.sim.unlockable_tiles();
    const key = `${info.enabled}|${info.tokens}|${this.open}|${unlocked.join(',')}`;
    if (key === this.lastKey) return;
    this.lastKey = key;

    this.shade.clear();
    this.border.clear();
    if (!info.enabled) {
      this.clearButtons();
      return;
    }

    const unlockedSet = new Set<string>();
    for (let i = 0; i + 1 < unlocked.length; i += 2) {
      unlockedSet.add(`${unlocked[i]},${unlocked[i + 1]}`);
    }
    const unlockableSet = new Set<string>();
    for (let i = 0; i + 1 < unlockable.length; i += 2) {
      unlockableSet.add(`${unlockable[i]},${unlockable[i + 1]}`);
    }

    const half = info.size / 2;
    for (let ty = -info.radius; ty <= info.radius; ty++) {
      for (let tx = -info.radius; tx <= info.radius; tx++) {
        const minX = info.originX + tx * info.size - half;
        const minY = info.originY + ty * info.size - half;
        const id = `${tx},${ty}`;
        if (unlockedSet.has(id)) {
          const edges = tileBorder(unlockedSet, tx, ty);
          for (const [x1, y1, x2, y2] of edges) {
            this.border
              .moveTo(minX + x1 * info.size, minY + y1 * info.size)
              .lineTo(minX + x2 * info.size, minY + y2 * info.size);
          }
          if (edges.length) this.border.stroke({ width: 3.5, color: 0xffffff, alpha: 0.72 });
        } else {
          const isAdj = unlockableSet.has(id);
          const alpha = this.open && isAdj ? 0.16 : 0.34;
          this.shade.rect(minX, minY, info.size, info.size).fill({ color: INK, alpha });
          if (this.open && isAdj) {
            this.border
              .rect(minX + 4, minY + 4, info.size - 8, info.size - 8)
              .stroke({ width: 4, color: 0x51cf66, alpha: 0.9 });
          } else {
            this.border
              .rect(minX, minY, info.size, info.size)
              .stroke({ width: 1.5, color: 0xffffff, alpha: 0.18 });
          }
        }
      }
    }

    // Sync clickable DOM "+" buttons on adjacent locked tiles when tile mode is open.
    const activeKeys = new Set<string>();
    if (this.open) {
      for (let i = 0; i + 1 < unlockable.length; i += 2) {
        const tx = unlockable[i];
        const ty = unlockable[i + 1];
        const id = `${tx},${ty}`;
        activeKeys.add(id);
        let btn = this.buttons.get(id);
        if (!btn) {
          btn = element('button', {
            type: 'button',
            className: 'tile-unlock-pin',
            textContent: '+',
            ariaLabel: `Unlock map tile (${tx}, ${ty})`,
          });
          btn.dataset.tx = String(tx);
          btn.dataset.ty = String(ty);
          btn.addEventListener('click', (e) => {
            e.stopPropagation();
            this.onUnlock(tx, ty);
          });
          this.host.append(btn);
          this.buttons.set(id, btn);
        }
        btn.disabled = info.tokens <= 0;
        btn.title = info.tokens > 0 ? 'Click to unlock this tile' : 'Level up to earn a tile unlock token';
      }
    }
    for (const [id, btn] of this.buttons) {
      if (!activeKeys.has(id)) {
        btn.remove();
        this.buttons.delete(id);
      }
    }
  }

  /** Positions any active "+" tile buttons on screen from world coordinates. */
  place(worldToScreen: (x: number, y: number) => [number, number]) {
    if (this.buttons.size === 0) return;
    const info = this.info();
    for (const btn of this.buttons.values()) {
      const tx = Number(btn.dataset.tx);
      const ty = Number(btn.dataset.ty);
      const cx = info.originX + tx * info.size;
      const cy = info.originY + ty * info.size;
      const [sx, sy] = worldToScreen(cx, cy);
      btn.style.left = `${sx}px`;
      btn.style.top = `${sy}px`;
    }
  }

  private clearButtons() {
    for (const btn of this.buttons.values()) btn.remove();
    this.buttons.clear();
  }
}
