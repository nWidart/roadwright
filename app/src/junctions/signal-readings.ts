import type { LightPlan, PlanPhase } from '../panel-types';

export type Before = Pick<LightPlan, 'history' | 'phases'> & { layout: string };

/** A phase has no ID. Only compare the same lanes, connections and ordered
 *  turns, including whether each movement has to give way. */
export function phaseLayout(node: number, roads: string, phases: PlanPhase[]) {
  return JSON.stringify([node, roads, phases.map(phase => phase.moves)]);
}

/** The plan is a fresh snapshot from the simulation. Keep the original
 *  reading while several presses adjust the same cycle. */
export function beforeTiming(previous: Before | undefined, layout: string, plan: LightPlan): Before | undefined {
  if (previous?.layout === layout) return previous;
  const { phases, history } = plan;
  return history.some(h => h.samples) ? { layout, phases, history } : undefined;
}

export function reading(before: Before | undefined, at: number, step: number) {
  const sample = before?.history[at];
  if (!before || !sample?.samples || !before.phases[at].moves.length) return '';
  const { peak, green, used, samples } = sample;
  const use = green ? Math.round(100 * used / green) + '% used' : 'No green measured';
  return `Before · ${before.phases[at].green} s green · Peak ${peak} · ${use} over ${Number((samples * step).toFixed(1))} s`;
}
