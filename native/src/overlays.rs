//! Read only the active layer. Lane shapes change with the map, while
//! the readings can change every step.
use crate::Game;

#[derive(uniffi::Enum)]
pub enum TrafficLayer {
    Congestion,
    Flow,
    Usage,
}

#[derive(uniffi::Record)]
pub struct TrafficLanes {
    pub lines: Vec<f32>,
    pub levels: Vec<f32>,
    pub width: f32,
}

#[uniffi::export]
impl Game {
    pub fn traffic_values(&self, layer: TrafficLayer) -> Vec<f32> {
        let sim = &self.0.lock().unwrap().sim;
        match layer {
            TrafficLayer::Congestion => sim.road_slowness(),
            TrafficLayer::Flow => sim.lane_delays(),
            TrafficLayer::Usage => sim.lane_usage(),
        }
    }

    pub fn traffic_lanes(&self) -> TrafficLanes {
        let sim = &self.0.lock().unwrap().sim;
        TrafficLanes {
            lines: sim.lanes(),
            levels: sim.lane_levels(),
            width: sim::graph::LANE_WIDTH,
        }
    }

    pub fn road_levels(&self) -> Vec<f32> {
        self.0.lock().unwrap().sim.road_levels()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Game, TrafficLayer};

    #[test]
    fn overlays_read_the_web_lanes_and_roads_without_changing_the_town() {
        let mut web = sim_wasm::Sim::scenario("peak").unwrap();
        for (x, y, a, b) in [(215., 480., 285., 480.), (250., 480., 250., 290.)] {
            web.road_click(x, y, 6., true, true, 30. / 3.6);
            assert!(web.road_click(a, b, 6., true, true, 30. / 3.6));
            web.road_stop();
        }
        let before = web.save();
        let game = Game::with(sim_wasm::Sim::from_bytes(&before).unwrap());
        let lanes = game.traffic_lanes();
        assert_eq!(lanes.lines, web.lanes());
        assert_eq!(lanes.levels, web.lane_levels());
        assert_eq!(game.road_levels(), web.road_levels());
        assert_eq!(game.save(), before);
        for _ in 0..2100 {
            web.step();
        }
        game.advance(2100);
        assert!(web.lane_usage().iter().any(|&v| v > 0.));
        assert!(web.lane_delays().iter().any(|&v| v > 0.));
        assert_eq!(
            game.traffic_values(TrafficLayer::Congestion),
            web.road_slowness()
        );
        assert_eq!(game.traffic_values(TrafficLayer::Flow), web.lane_delays());
        assert_eq!(game.traffic_values(TrafficLayer::Usage), web.lane_usage());
        assert_eq!(game.save(), web.save());
    }
}
