//! Roadside stops and bus lines. Coordinates are map metres.
use super::Sim;
use glam::Vec2;
use sim::vehicle::VehicleClass;
use wasm_bindgen::prelude::*;

fn points(values: &[f32]) -> Vec<Vec2> {
    values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Vec2::new(p[0], p[1]))
        .collect()
}

#[wasm_bindgen]
impl Sim {
    pub fn bus_stop(&self, x: f32, y: f32, reach: f32) -> Vec<f32> {
        self.town
            .bus_stop(self.world.graph(), Vec2::new(x, y), reach)
            .map_or_else(Vec::new, |p| p.to_array().to_vec())
    }

    pub fn bus_plan(&self, stops: &[f32], editing: Option<u32>) -> String {
        self.town
            .bus_plan(&self.world, &points(stops), editing.unwrap_or(0))
            .to_string()
    }

    pub fn bus_paths(&self, id: u32) -> String {
        self.bus_paths_for_view(id, false)
    }

    pub fn shelter_preview(&self, x: f32, y: f32) -> Vec<f32> {
        self.town
            .shelter_preview(self.world.graph(), Vec2::new(x, y))
            .map_or_else(Vec::new, |(kerb, along)| {
                vec![kerb.x, kerb.y, along.x, along.y]
            })
    }

    pub fn bus_shelters(&self) -> String {
        serde_json::to_string(&self.town.bus_shelters(self.world.graph())).unwrap()
    }

    /// After its boarding time a bus held at the first stop by the
    /// timetable has the same simulation state as a reserve at the depot.
    /// Keep the visible fleet numbers with the browser's camera settings.
    pub fn boarding_ids(&self) -> Vec<u32> {
        self.boarding
            .iter()
            .flat_map(|b| [b.line, b.index as u32])
            .collect()
    }

    pub fn restore_boarding(&mut self, ids: &[u32]) {
        self.frame
            .truncate(self.world.vehicle_count() * super::FLOATS_PER_VEHICLE);
        self.draw_boarding_buses(ids.as_chunks::<2>().0);
    }

    pub fn bus_queues(&self) -> Vec<u32> {
        self.town.bus_queues(&self.world)
    }

    pub fn bus_stops(&self) -> String {
        serde_json::to_string(&self.town.bus_stops()).unwrap()
    }

    pub fn place_bus_stop(&mut self, x: f32, y: f32) -> Result<u32, JsError> {
        self.try_place_bus_stop(x, y)
            .map_err(|msg| JsError::new(&msg))
    }

    pub fn rename_bus_stop(&mut self, id: u32, name: &str) -> bool {
        let changed = self.town.rename_bus_stop(id, name);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn remove_bus_stop(&mut self, id: u32) -> bool {
        let changed = self.town.remove_bus_stop(id);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn bus_lines(&self) -> String {
        serde_json::to_string(&self.town.bus_lines(&self.world)).unwrap()
    }

    pub fn bus_arrivals(&self, id: u32) -> String {
        serde_json::to_string(&self.town.bus_arrivals(&self.world, id)).unwrap()
    }

    pub fn bus_finances(&self) -> String {
        self.town.bus_finances(&self.world).to_string()
    }

    pub fn bus_history(&self, id: u32) -> String {
        serde_json::to_string(&self.town.bus_history(&self.world, id)).unwrap()
    }

    pub fn set_bus_line(
        &mut self,
        id: u32,
        stops: &[f32],
        fleet: usize,
        interval: u32,
    ) -> Result<u32, JsError> {
        if !stops.len().is_multiple_of(2) {
            return Err(JsError::new("Incomplete stop."));
        }
        let saved = self
            .town
            .set_line(&mut self.world, id, points(stops), fleet, interval)
            .map_err(|msg| JsError::new(&msg))?;
        self.edit_revision += 1;
        self.write_frame();
        Ok(saved)
    }

    pub fn set_bus_service(
        &mut self,
        id: u32,
        stops: &[f32],
        hours: &[u8],
        interval: u32,
    ) -> Result<u32, JsError> {
        self.try_set_bus_service(id, stops, hours, interval)
            .map_err(|msg| JsError::new(&msg))
    }

    pub fn label_bus_line(&mut self, id: u32, name: &str, colour: u8) -> bool {
        let changed = self.town.label_line(id, name, colour);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn move_bus(&mut self, from: u32, to: u32) -> bool {
        if !self.town.move_bus(&mut self.world, from, to) {
            return false;
        }
        self.edit_revision += 1;
        self.write_frame();
        true
    }

    pub fn pause_bus_line(&mut self, id: u32, paused: bool) -> bool {
        if !self.town.pause_line(&mut self.world, id, paused) {
            return false;
        }
        self.edit_revision += 1;
        self.write_frame();
        true
    }

    pub fn remove_bus_line(&mut self, id: u32) -> bool {
        if !self.town.remove_line(&mut self.world, id) {
            return false;
        }
        self.edit_revision += 1;
        self.write_frame();
        true
    }
}

/// Retain the arrival pose only until dispatch, withdrawal or a road edit.
pub(super) struct Boarding {
    pub line: u32,
    pub index: usize,
    pub front: Vec2,
    pub heading: Vec2,
    ready: u64,
    roads: u32,
}

impl Sim {
    pub fn bus_paths_for_view(&self, id: u32, orbit: bool) -> String {
        self.town
            .bus_paths(self.world.graph(), id, orbit)
            .to_string()
    }

    pub fn bus_plan_for_view(&self, stops: &[f32], editing: u32, orbit: bool) -> String {
        self.town
            .bus_plan_for_view(&self.world, &points(stops), editing, orbit)
            .to_string()
    }

    // Both clients use the same edits. Only the browser can construct a JsError.
    pub fn try_place_bus_stop(&mut self, x: f32, y: f32) -> Result<u32, String> {
        let id = self
            .town
            .place_bus_stop(self.world.graph(), Vec2::new(x, y))?;
        self.edit_revision += 1;
        Ok(id)
    }

    pub fn try_set_bus_service(
        &mut self,
        id: u32,
        stops: &[f32],
        hours: &[u8],
        interval: u32,
    ) -> Result<u32, String> {
        if !stops.len().is_multiple_of(2) || !hours.len().is_multiple_of(2) {
            return Err("Incomplete stop or period.".into());
        }
        let periods = hours.as_chunks::<2>().0.to_vec();
        let saved = self
            .town
            .set_service(&mut self.world, id, points(stops), periods, interval)?;
        self.edit_revision += 1;
        self.write_frame();
        Ok(saved)
    }

    pub(super) fn draw_boarding_buses(&mut self, restored: &[[u32; 2]]) {
        let roads = self.road_changes();
        let mut next = Vec::new();
        self.town
            .buses_at_stops(&self.world, |line, index, ready, from, at, arrived| {
                let previous = self
                    .boarding
                    .iter()
                    .position(|b| (b.line, b.index, b.ready) == (line, index, ready))
                    .map(|i| self.boarding.swap_remove(i));
                if !arrived && previous.is_none() && !restored.contains(&[line, index as u32]) {
                    return;
                }
                let bus = if let Some(bus) = previous.filter(|b| b.roads == roads) {
                    bus
                } else {
                    let Some((front, heading)) =
                        self.town.bus_arrival_pose(self.world.graph(), from, at)
                    else {
                        return;
                    };
                    Boarding {
                        line,
                        index,
                        ready,
                        front,
                        heading,
                        roads,
                    }
                };
                let Vec2 { x, y } = bus.front;
                let angle = super::angle(bus.heading);
                let kind = VehicleClass::Bus.code();
                self.frame
                    .extend([x, y, x, y, angle, 0., 0., 0., kind, angle, 0., 0., 0., 0.]);
                next.push(bus);
            });
        self.boarding = next;
    }
}

#[cfg(test)]
mod tests {
    use crate::{FLOATS_PER_VEHICLE, Sim};
    use sim::{graph::Graph, town::Town, world::World};

    fn service(fleet: usize) -> Sim {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(350., 0.);
        graph.add_road(a, b, 8.);
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.set_bus_line(0, &[40., 0., 150., 0., 260., 0.], fleet, 10)
            .unwrap();
        sim
    }

    #[test]
    fn one_bus_stays_visible_and_selected_across_four_stops_and_a_reload() {
        let mut sim = service(1);
        assert_eq!(sim.draw_count(), 0);
        sim.step();
        assert!(sim.pick(sim.frame[0] - 5., sim.frame[1], 2.));
        let mut stops = vec![];
        let mut moving = true;
        for _ in 0..2000 {
            sim.step();
            assert_eq!(sim.draw_count(), 1);
            assert_eq!(sim.frame.len(), FLOATS_PER_VEHICLE);
            assert_eq!(sim.frame[8], 3.);
            assert!(sim.inspect().contains("Bus 1"));
            assert_eq!(sim.inspected_vehicle_row(), Some(0));
            let targets = sim.vehicle_targets(|_| None, |line, index| Some((line, index)));
            let (line, index) = targets[0].expect("A bus keeps its fleet slot at a stop");
            assert!(sim.pick_bus(line, index));
            assert_eq!(
                sim.inspection_levels().len() * 2,
                sim.native_inspection_route().len()
            );
            let on_road = sim.vehicle_count() > 0;
            if moving && !on_road {
                stops.push(sim.frame[0].round() as i32);
                assert!(sim.frame[1].abs() > 1.);
                let copy = Sim::load(&sim.save()).unwrap();
                assert_eq!(copy.draw_count(), 1);
                assert!((copy.frame[0] - sim.frame[0]).abs() < 0.1);
                let facing = sim.frame[4].cos();
                sim = copy;
                assert!(sim.pick(sim.frame[0] - 5. * facing, sim.frame[1], 2.));
                assert!(sim.inspect().contains("Bus 1"));
            }
            if !moving && on_road && stops.len() == 4 {
                break;
            }
            moving = on_road;
        }
        assert_eq!(stops, [150, 260, 150, 40]);
        assert_eq!(sim.vehicle_count(), 1);
    }

    #[test]
    fn reloading_a_long_layover_keeps_the_returned_bus_but_not_the_reserves() {
        let mut sim = service(3);
        // This round trip is much shorter than the minimum departure gap.
        sim.set_bus_line(1, &[40., 0., 70., 0.], 3, 40).unwrap();
        for _ in 0..400 {
            sim.step();
            if sim
                .boarding
                .iter()
                .any(|b| b.front.x < 45. && b.ready < sim.world.tick())
            {
                break;
            }
        }
        let stopped = sim.boarding_ids();
        assert_eq!(stopped, [1, 0]);
        assert_eq!(sim.draw_count(), 1);
        let mut copy = Sim::load(&sim.save()).unwrap();
        copy.restore_boarding(&stopped);
        assert_eq!(copy.boarding_ids(), stopped);
        assert_eq!(copy.draw_count(), sim.draw_count());
    }

    #[test]
    fn reserve_paused_and_removed_buses_leave_no_models() {
        let mut sim = service(3);
        sim.step();
        assert_eq!(sim.draw_count(), 1);
        let mut one = service(1);
        one.step();
        for _ in 0..600 {
            if one.vehicle_count() == 0 {
                break;
            }
            one.step();
        }
        assert_eq!(one.vehicle_count(), 0);
        assert_eq!(one.draw_count(), 1);
        assert!(one.pause_bus_line(1, true));
        assert_eq!(one.draw_count(), 0);
        assert!(one.pause_bus_line(1, false));
        assert_eq!(one.draw_count(), 0);
        assert!(one.remove_bus_line(1));
        assert_eq!(one.draw_count(), 0);
    }
}
