import type { Sim } from './pkg/sim_wasm.js';

export interface Request {
  revision: number;
  index: number;
  count: number;
  save?: Uint8Array;
  generated?: boolean;
}

export interface Reply {
  revision: number;
  index: number;
  choices: Uint8Array;
}

const LOOKAHEAD = 6;
const START_AT = 500;

/** The page owns the town. A worker runs a copy a few ticks ahead to
 *  choose routes and driving actions. Never wait for it to paint a frame. */
export class Steps {
  private worker?: Worker;
  private disabled = false;
  private revision = -1;
  private index = 0;
  private requested = 0;
  private received = 0;
  private quiet = 0;
  private ready = new Map<number, Uint8Array>();

  constructor(
    private sim: Sim,
    private start = () => new Worker(new URL('./driving-worker.ts', import.meta.url), { type: 'module' }),
  ) {}

  private stop() {
    this.disabled = true;
    this.worker?.terminate();
    this.ready.clear();
  }

  private prepare() {
    if (this.disabled) return;
    if (!this.worker) {
      if (this.sim.vehicle_count() < START_AT) return;
      this.worker = this.start();
      this.worker.onerror = event => {
        event.preventDefault();
        this.stop();
      };
      this.worker.onmessage = ({ data }: MessageEvent<Reply | null>) => {
        if (!data) return this.stop();
        if (data.revision !== this.revision) return;
        this.received = data.index + 1;
        if (data.index >= this.index) this.ready.set(data.index, data.choices);
      };
    }
    const revision = this.sim.edit_revision();
    if (revision !== this.revision) {
      // Wait for a brush stroke to settle before copying the town again.
      this.quiet = this.revision < 0 ? 0 : 4;
      this.revision = revision;
      this.ready.clear();
      this.index = this.requested = this.received = 0;
    }
    if (this.quiet > 0) {
      this.quiet--;
      return;
    }
    const request: Request = {
      revision, index: this.requested, count: this.index + LOOKAHEAD - this.requested,
    };
    if (!this.requested) {
      request.save = this.sim.save();
      request.generated = this.sim.generated_play();
    }
    // Bound the queue even when the worker is suspended or can't keep up.
    if (this.requested - this.received > 4 * LOOKAHEAD) return this.stop();
    this.worker.postMessage(request, request.save ? [request.save.buffer] : []);
    this.requested += request.count;
    const choices = this.ready.get(this.index);
    this.ready.delete(this.index++);
    return choices;
  }

  advance() {
    let choices;
    try {
      choices = this.prepare();
    } catch {
      // Workers can be unavailable, for example on a restricted page.
      this.stop();
    }
    if (!choices || !this.sim.follow_step(this.revision, choices)) this.sim.step();
  }
}
