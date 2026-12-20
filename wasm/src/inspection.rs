//! Pick a building or a driver and show their details and route.

use super::preview::mark;
use super::{MARK_GOING_TO, MARK_HERE, MARK_HOME, MARK_WORK, Selected, Sim};
use glam::Vec2;
use hecs::Entity;
use sim::town::{Building, Person};
use sim::vehicle::{Motion, Route, VehicleClass};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// The live segment, lane counts, speed in km/h and bus flags for Look.
    #[wasm_bindgen(js_name = inspected_road)]
    pub fn road_properties(&self) -> Vec<u32> {
        let Some((id, road)) = self.inspected_road() else {
            return Vec::new();
        };
        let lanes = road.lanes();
        vec![
            id,
            lanes.forward.into(),
            lanes.backward.into(),
            sim::catalogue::kmh(road.speed_limit),
            lanes.bus[0].into(),
            lanes.bus[1].into(),
        ]
    }

    /// Picks what the inspector looks at: the car within `reach` metres of a
    /// point, or the building there. Returns whether there was anything to
    /// pick.
    pub fn pick(&mut self, x: f32, y: f32, reach: f32) -> bool {
        let point = Vec2::new(x, y);
        let picked_vehicle = {
            let mut vehicles = self.world.entities().query::<(Entity, &Route, &Motion)>();
            vehicles
                .iter()
                .map(|(id, route, motion)| {
                    let (front, facing) = self.world.place(route, motion);
                    let len = motion.length();
                    let middle = front - facing * len / 2.0;
                    (id, middle.distance(point), len)
                })
                .filter(|&(_, apart, len)| apart <= reach.max(len / 2.0))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(vehicle, apart, _)| (vehicle, apart))
        };
        let half_bus = VehicleClass::Bus.length() / 2.;
        let parked = self
            .boarding
            .iter()
            .map(|bus| (bus, (bus.front - bus.heading * half_bus).distance(point)))
            .filter(|(_, apart)| *apart <= reach.max(half_bus))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((bus, apart)) = parked
            && picked_vehicle.is_none_or(|(_, moving)| apart < moving)
        {
            self.selected = Some(Selected::Bus(bus.line, bus.index));
            return true;
        }
        self.selected = picked_vehicle
            .and_then(|(vehicle, _)| self.vehicle_selection(vehicle))
            .or_else(|| self.town.building_at(point).map(Selected::Building))
            .or_else(|| {
                self.world
                    .graph()
                    .nearest_segment(point, reach)
                    .map(|(s, _)| Selected::Road(s))
            });
        self.selected.is_some()
    }

    pub fn pick_building(&mut self, x: f32, y: f32) -> bool {
        self.selected = self
            .town
            .building_at(Vec2::new(x, y))
            .map(Selected::Building);
        self.selected.is_some()
    }

    /// Picks a person, or a building, by the id that `inspect_building`
    /// gave it. Returns whether it is still there.
    pub fn pick_by_id(&mut self, id: &str) -> bool {
        let entities = self.town.entities();
        let picked = id.parse().ok().and_then(Entity::from_bits).and_then(|id| {
            if entities.get::<&Person>(id).is_ok() {
                Some(Selected::Person(id))
            } else {
                entities
                    .get::<&Building>(id)
                    .ok()
                    .map(|_| Selected::Building(id))
            }
        });
        if picked.is_some() {
            self.selected = picked;
        }
        picked.is_some()
    }

    /// What the building panel shows of the building picked, as JSON: see
    /// `sim::town::Report`. Empty when no building is picked.
    pub fn inspect_building(&self) -> String {
        let Some(Selected::Building(building)) = self.selected else {
            return String::new();
        };
        (self.town.report(&self.world, building))
            .and_then(|report| serde_json::to_string(&report).ok())
            .unwrap_or_default()
    }

    /// Stops inspecting.
    pub fn deselect(&mut self) {
        self.selected = None;
    }

    /// What there is to say about what was picked, a line for each thing.
    /// Empty when nothing is picked or it is no longer there.
    pub fn inspect(&self) -> String {
        match self.selected {
            Some(Selected::Person(person)) => self.town.describe(&self.world, person),
            Some(Selected::Building(building)) => {
                self.town.describe_building(&self.world, building)
            }
            Some(Selected::Road(road)) => self.town.describe_road(&self.world, road),
            Some(Selected::Bus(id, i)) => self.town.bus_note(id, i),
            Some(Selected::Freight(vehicle)) => self.town.freight_note(vehicle),
            None => None,
        }
        .unwrap_or_default()
    }

    /// Places to mark for the person picked, as x, y, kind: 0 where they
    /// are, 1 their home, 2 their work, 3 where they are driving to.
    pub fn inspect_marks(&self) -> Vec<f32> {
        self.marks_at(1.0, 0.0, 0.0)
    }

    /// Keep the camera and ring on the same frame as the driver's car.
    /// The last two arguments shift a point one level up onto the map.
    pub fn marks_at(&self, blend: f32, dx: f32, dy: f32) -> Vec<f32> {
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        let Some(places) = self.town.whereabouts(&self.world, person) else {
            return Vec::new();
        };
        let going_to = places.driving.map(|(to, _)| to);
        let mut marks = Vec::new();
        marks.extend(mark(places.home, MARK_HOME));
        if let Some(work) = places.work {
            marks.extend(mark(work, MARK_WORK));
        }
        if let Some(to) = going_to.filter(|&to| to != places.home && Some(to) != places.work) {
            marks.extend(mark(to, MARK_GOING_TO));
        }
        let mut now = places.now;
        if let Some((_, vehicle)) = places.driving
            && let Some(Some(pose)) = self.last_position.get(vehicle.id() as usize)
            && pose.vehicle == vehicle
            && let Some(row) = self
                .frame
                .get(pose.row..pose.row + super::FLOATS_PER_VEHICLE)
        {
            now = Vec2::new(row[2], row[3]).lerp(pose.position, blend)
                + Vec2::new(row[11], row[12]) * (blend * (1. - blend));
            let level = row[10] + (pose.height - row[10]) * blend;
            now += Vec2::new(dx, dy) * level;
        }
        marks.extend(mark(now, MARK_HERE));
        marks
    }

    /// The selected road or the way ahead of a driver, as x, y pairs.
    pub fn inspect_route(&self) -> Vec<f32> {
        self.route_at(0., 0.)
    }

    /// The selected road follows the slope of its deck in the angled view.
    pub fn route_at(&self, dx: f32, dy: f32) -> Vec<f32> {
        if let Some(Selected::Bus(id, i)) = self.selected {
            return self
                .town
                .bus_vehicle(id, i)
                .and_then(|vehicle| self.world.route_ahead(vehicle))
                .unwrap_or_default()
                .into_iter()
                .flat_map(|p| p.to_array())
                .collect();
        }
        if let Some(Selected::Road(road)) = self.selected
            && self.world.graph().segment_is_live(road)
        {
            let graph = self.world.graph();
            let line = &graph.segment(road).centre;
            return line
                .points()
                .iter()
                .zip(line.params())
                .flat_map(|(&p, &t)| (p + Vec2::new(dx, dy) * graph.height(road, t)).to_array())
                .collect();
        }
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        self.town
            .whereabouts(&self.world, person)
            .and_then(|places| places.driving)
            .and_then(|(_, vehicle)| self.world.route_ahead(vehicle))
            .map_or_else(Vec::new, |line| {
                line.iter().flat_map(|point| [point.x, point.y]).collect()
            })
    }
}

impl Sim {
    pub fn pick_road(&mut self, road: u32) -> bool {
        self.selected = self
            .live_road(road)
            .then_some(Selected::Road(sim::graph::SegmentId(road)));
        self.selected.is_some()
    }

    fn vehicle_selection(&self, vehicle: Entity) -> Option<Selected> {
        self.town
            .driver(vehicle)
            .map(Selected::Person)
            .or_else(|| {
                self.town
                    .bus_id(vehicle)
                    .map(|(id, i)| Selected::Bus(id, i))
            })
            .or_else(|| {
                self.town
                    .freight_note(vehicle)
                    .map(|_| Selected::Freight(vehicle))
            })
    }

    pub fn pick_vehicle(&mut self, id: u64) -> bool {
        self.selected = Entity::from_bits(id)
            .filter(|&id| self.world.entities().contains(id))
            .and_then(|id| self.vehicle_selection(id));
        self.selected.is_some()
    }

    pub fn pick_bus(&mut self, line: u32, index: u32) -> bool {
        self.selected = Some(Selected::Bus(line, index as usize));
        self.inspected_vehicle_row().is_some()
    }

    // Rows may already have changed when the input queue reaches a tap.
    // Send the full entity generation, or the fleet slot across bus stops.
    pub fn vehicle_targets<T: Copy>(
        &self,
        moving: impl Fn(u64) -> T,
        bus: impl Fn(u32, u32) -> T,
    ) -> Vec<T> {
        let mut targets = vec![moving(0); self.draw_count() - self.boarding.len()];
        for (id, motion) in self.world.entities().query::<(Entity, &Motion)>().iter() {
            let Some(pose) = self.last_position[id.id() as usize].filter(|p| p.vehicle == id)
            else {
                continue;
            };
            let target = if motion.class == VehicleClass::Bus
                && let Some((line, index)) = self.town.bus_id(id)
            {
                bus(line, index as u32)
            } else {
                moving(id.to_bits().get())
            };
            targets[pose.row / super::FLOATS_PER_VEHICLE] = target;
        }
        targets.extend(self.boarding.iter().map(|b| bus(b.line, b.index as u32)));
        targets
    }

    fn inspected_vehicle(&self) -> Option<Entity> {
        match self.selected? {
            Selected::Person(person) => {
                let person = self.town.entities().get::<&Person>(person).ok()?;
                let sim::town::Place::Driving(drive) = &person.place else {
                    return None;
                };
                Some(drive.vehicle)
            }
            Selected::Freight(vehicle) => Some(vehicle),
            Selected::Bus(id, index) => self.town.bus_vehicle(id, index),
            _ => None,
        }
    }

    pub fn inspection_levels(&self) -> Vec<f32> {
        if let Some((id, road)) = self.inspected_road() {
            let graph = self.world.graph();
            return road
                .centre
                .params()
                .iter()
                .map(|&t| graph.height(sim::graph::SegmentId(id), t))
                .collect();
        }
        self.inspected_vehicle()
            .and_then(|id| self.world.route_levels(id))
            .unwrap_or_default()
    }

    pub fn usual_levels(&self) -> Vec<f32> {
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        self.town
            .usual_levels(self.world.graph(), person)
            .unwrap_or_default()
    }

    // Native drawing interpolates this row of vehicle_positions. Look it up
    // again each step: arrivals and departures can change the order.
    pub fn inspected_vehicle_row(&self) -> Option<usize> {
        let Some(vehicle) = self.inspected_vehicle() else {
            let Selected::Bus(id, index) = self.selected? else {
                return None;
            };
            return self
                .boarding
                .iter()
                .position(|bus| (bus.line, bus.index) == (id, index))
                .map(|i| self.draw_count() - self.boarding.len() + i);
        };
        let pose = self.last_position.get(vehicle.id() as usize)?.as_ref()?;
        (pose.vehicle == vehicle && self.world.entities().contains(vehicle))
            .then_some(pose.row / super::FLOATS_PER_VEHICLE)
    }

    pub fn inspected_road(&self) -> Option<(u32, &sim::graph::Segment)> {
        let Selected::Road(id) = self.selected? else {
            return None;
        };
        let graph = self.world.graph();
        graph.segment_is_live(id).then(|| (id.0, graph.segment(id)))
    }

    pub fn native_inspection_route(&self) -> Vec<f32> {
        if let Some(Selected::Freight(vehicle)) = self.selected {
            return self
                .world
                .route_ahead(vehicle)
                .unwrap_or_default()
                .into_iter()
                .flat_map(|point| point.to_array())
                .collect();
        }
        self.inspect_route()
    }
}
