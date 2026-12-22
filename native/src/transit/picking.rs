//! Which line a tap on the map means. Follows the click in
//! transit/buses.ts, after the stops had their turn.
use crate::{Game, valid_point};
use serde::Deserialize;

#[derive(Deserialize)]
struct Line {
    id: u32,
    stops: Vec<[f64; 2]>,
}

/// How far a point is from the nearest stretch of a path, m.
fn distance(point: [f64; 2], path: &[Vec<f64>]) -> f64 {
    let mut nearest = f64::INFINITY;
    for pair in path.windows(2) {
        let ([x, y, ..], [u, v, ..]) = (&pair[0][..], &pair[1][..]) else {
            continue;
        };
        let (dx, dy) = (u - x, v - y);
        let (px, py) = (point[0] - x, point[1] - y);
        let length = dx * dx + dy * dy;
        let along = if length > 0. {
            ((px * dx + py * dy) / length).clamp(0., 1.)
        } else {
            0.
        };
        nearest = nearest.min((px - along * dx).hypot(py - along * dy));
    }
    nearest
}

#[uniffi::export]
impl Game {
    /// The bus line that passes within `reach` metres of a tap. When several
    /// do, tapping again goes on to the next one after `selected`, which is
    /// 0 with no line picked. Try the stops first, and do not ask while one
    /// line shows alone. It plans every route, so call it for a tap only.
    pub fn bus_line_at(&self, x: f32, y: f32, reach: f32, selected: u32) -> Option<u32> {
        if !valid_point(x, y, reach) {
            return None;
        }
        let state = self.0.lock().unwrap();
        let lines: Vec<Line> = serde_json::from_str(&state.sim.bus_lines()).ok()?;
        let (point, reach) = ([x, y].map(f64::from), f64::from(reach));
        let near: Vec<u32> = lines
            .iter()
            .filter(|line| {
                let at_stop =
                    |stop: &[f64; 2]| (stop[0] - point[0]).hypot(stop[1] - point[1]) <= reach;
                if line.stops.iter().any(at_stop) {
                    return true;
                }
                let paths = state.sim.bus_paths_for_view(line.id, false);
                let paths: Vec<Vec<Vec<f64>>> = serde_json::from_str(&paths).unwrap_or_default();
                paths.iter().any(|path| distance(point, path) <= reach)
            })
            .map(|line| line.id)
            .collect();
        let next = near
            .iter()
            .position(|id| *id == selected)
            .map_or(0, |i| i + 1);
        near.get(next % near.len().max(1)).copied()
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    fn line(game: &Game, stops: [f32; 4]) -> u32 {
        let edit = BusEdit::Service {
            id: 0,
            stops: stops.to_vec(),
            periods: vec![0, 1],
            interval: 10,
        };
        let result = game.change_bus(edit);
        assert_eq!(result.problem, "");
        result.id
    }

    #[test]
    fn a_tap_opens_the_line_on_the_street_and_then_the_next_one() {
        let game = classic_town(Some("river".into())).unwrap();
        assert_eq!(game.bus_line_at(130., 400., 8., 0), None);
        let first = line(&game, [130., 360., 130., 460.]);
        // Between the stops, a little beside the street.
        assert_eq!(game.bus_line_at(134., 410., 8., 0), Some(first));
        assert_eq!(game.bus_line_at(134., 410., 8., first), Some(first));
        assert_eq!(game.bus_line_at(160., 410., 8., 0), None);
        let second = line(&game, [130., 370., 130., 450.]);
        assert_eq!(game.bus_line_at(134., 410., 8., first), Some(second));
        assert_eq!(game.bus_line_at(134., 410., 8., second), Some(first));
        // A line picked elsewhere starts from the first one here.
        assert_eq!(game.bus_line_at(134., 410., 8., 99), Some(first));
        assert_eq!(game.bus_line_at(f32::NAN, 410., 8., 0), None);
    }
}
