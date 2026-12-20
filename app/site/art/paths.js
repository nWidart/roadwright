// The same distances place the lamps, vehicles and moving route highlights.
export function path(points) {
  const distances = [0];
  let length = 0;
  for (let i = 2; i < points.length; i += 2) {
    length += Math.hypot(points[i] - points[i - 2], points[i + 1] - points[i - 1]);
    distances.push(length);
  }

  function sample(at, offset = 0) {
    let n = 1;
    while (n < distances.length - 1 && distances[n] < at) n++;
    const i = n * 2;
    const size = distances[n] - distances[n - 1] || 1;
    const dx = (points[i] - points[i - 2]) / size, dy = (points[i + 1] - points[i - 1]) / size;
    const along = at - distances[n - 1];
    return [points[i - 2] + dx * along + dy * offset, points[i - 1] + dy * along - dx * offset, dx, dy];
  }
  return { points, length, sample };
}
