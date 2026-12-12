// Exposed edges in tile units, measured from the top left corner.
export function tileBorder(unlocked: ReadonlySet<string>, x: number, y: number) {
  const edges: [number, number, number, number][] = [];
  if (!unlocked.has(`${x},${y - 1}`)) edges.push([0, 0, 1, 0]);
  if (!unlocked.has(`${x + 1},${y}`)) edges.push([1, 0, 1, 1]);
  if (!unlocked.has(`${x},${y + 1}`)) edges.push([1, 1, 0, 1]);
  if (!unlocked.has(`${x - 1},${y}`)) edges.push([0, 1, 0, 0]);
  return edges;
}
