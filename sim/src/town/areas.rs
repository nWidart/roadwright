//! Named towns and their districts. Plot centres determine membership.
//! Keep visit locations so redrawing a border also updates the comparison.
use super::*;
use logistics::Order;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod region;

const CELL_METRES: f32 = 25.;

pub(super) struct Visit {
    pub tick: u64,
    pub home: Vec2,
    pub shop: Vec2,
    pub bus: bool,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Area {
    pub(super) id: u32,
    pub(super) parent: u32,
    pub(super) name: String,
    pub(super) cells: Vec<[i32; 2]>,
    // 0 is ordinary shopping, 1 food, 2 crafts, 3 tools.
    pub(super) market: u8,
}

impl Area {
    /// Pick the painted cell nearest the centre. A crescent or two islands
    /// can have their centre in another town.
    fn pin(&self) -> Vec2 {
        let middle = |[x, y]: [i32; 2]| Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * CELL_METRES;
        let centre = self.cells.iter().copied().map(middle).sum::<Vec2>() / self.cells.len() as f32;
        self.cells
            .iter()
            .copied()
            .map(middle)
            .min_by(|a, b| {
                a.distance_squared(centre)
                    .total_cmp(&b.distance_squared(centre))
            })
            .expect("validated areas contain at least one cell")
    }

    fn contains(&self, p: Vec2) -> bool {
        self.cells
            .binary_search(&(p / CELL_METRES).floor().as_ivec2().to_array())
            .is_ok()
    }
}

/// A validated set of borders for Undo. Trips stay with the live town.
pub struct AreaPlan(Vec<Area>);

impl Town {
    pub fn swap_areas(&mut self, plan: &mut AreaPlan) {
        std::mem::swap(&mut self.areas, &mut plan.0);
    }

    pub fn set_areas(&mut self, data: &str) -> Result<(), &'static str> {
        self.replace_areas(data).map(drop)
    }

    pub fn replace_areas(&mut self, data: &str) -> Result<AreaPlan, &'static str> {
        let mut areas: Vec<Area> = serde_json::from_str(data).map_err(|_| "Invalid area data.")?;
        for area in &mut areas {
            area.cells.sort_unstable();
        }
        Self::validate_areas(&areas)?;
        Ok(AreaPlan(std::mem::replace(&mut self.areas, areas)))
    }

    pub(super) fn validate_areas(areas: &[Area]) -> Result<(), &'static str> {
        if areas.len() > 128 {
            return Err("Use up to 128 towns and districts.");
        }
        let mut occupied = std::collections::HashSet::new();
        for (i, a) in areas.iter().enumerate() {
            if a.id == 0 || a.market > 3 || areas[..i].iter().any(|other| other.id == a.id) {
                return Err("Invalid area.");
            }
            if a.name.trim().is_empty()
                || a.name.chars().count() > 32
                || a.name.chars().any(char::is_control)
            {
                return Err("Enter a name of 1–32 characters.");
            }
            if a.cells.is_empty()
                || a.cells.windows(2).any(|p| p[0] >= p[1])
                || a.cells.iter().flatten().any(|v| v.unsigned_abs() > 40000)
            {
                return Err("Paint an area on the map.");
            }
            if a.parent != 0 {
                let parent = areas
                    .iter()
                    .find(|p| p.id == a.parent && p.parent == 0)
                    .ok_or("Choose a town for this district.")?;
                if a.cells
                    .iter()
                    .any(|cell| parent.cells.binary_search(cell).is_err())
                {
                    return Err("Districts must stay inside their town.");
                }
            }
            if a.cells
                .iter()
                .any(|cell| !occupied.insert((a.parent, *cell)))
            {
                return Err("Areas at the same level cannot overlap.");
            }
            if areas[..i].iter().any(|o| {
                o.parent == a.parent && o.name.trim().to_lowercase() == a.name.trim().to_lowercase()
            }) {
                return Err("That name is already in use here.");
            }
        }
        Ok(())
    }

    fn area_at(&self, p: Vec2) -> Option<&Area> {
        self.areas
            .iter()
            .filter(|a| a.contains(p))
            .max_by_key(|a| a.parent != 0)
    }

    pub fn area_name(&self, p: Vec2) -> String {
        let Some(a) = self.area_at(p) else {
            return String::new();
        };
        match self.areas.iter().find(|other| other.id == a.parent) {
            None => a.name.clone(),
            Some(town) => format!("{} · {}", a.name, town.name),
        }
    }

    fn market_product(market: u8) -> Option<(&'static str, Resource)> {
        match market {
            1 => Some(("Food", Resource::Food)),
            2 => Some(("Craft", Resource::CopperGoods)),
            3 => Some(("Tool", Resource::Steel)),
            _ => None,
        }
    }

    /// Local visits can continue when a shop cannot serve its regional market.
    pub(super) fn market_note(&self, id: Entity, b: &Building, tick: u64) -> String {
        let market = self.area_at(b.pos).map_or(0, |area| area.market);
        let Some((name, product)) = Self::market_product(market) else {
            return "Local shop. Recent deliveries improve satisfaction.".into();
        };
        if self.market_open(id, b, market, tick) {
            format!("{name} market open · worker assigned and goods supplied.")
        } else if !Order::at(id, b.model).any(|o| o.1.unwrap_or(Resource::Food) == product) {
            format!(
                "Local sales only. This shop cannot sell {}.",
                product.name()
            )
        } else if b.taken == 0 {
            format!("{name} market needs an assigned worker.")
        } else if b.model == Model::SmallCommercial {
            "Food market needs a fresh delivery of food, grain or fish.".into()
        } else {
            format!(
                "{name} market needs a fresh delivery of {}.",
                product.name()
            )
        }
    }

    fn market_open(&self, id: Entity, b: &Building, market: u8, tick: u64) -> bool {
        if b.kind != Kind::Commercial || b.taken == 0 {
            return false;
        }
        let Some((_, product)) = Self::market_product(market) else {
            return false;
        };
        // Small shops accept grain or fish instead of finished food.
        Order::at(id, b.model).any(|order| {
            order.1.unwrap_or(Resource::Food) == product
                && self.freight.inbound.get(&order).is_some_and(|h| {
                    tick.saturating_sub(h.last_tick) as f32 * DT <= logistics::delivery_fresh()
                })
        })
    }

    /// One day in three a resident looks for a particular kind of outing.
    /// No extra random draws, and never send someone away just to cross a border.
    pub(super) fn outing_destination(
        &mut self,
        world: &World,
        id: Entity,
        here: Entity,
        wants_out: bool,
    ) -> Option<Entity> {
        let p = self.entities.get::<&Person>(id).ok()?;
        let home = p.home;
        let slot = (p.name.wrapping_add(day(world.tick()))) % 9;
        drop(p);
        if slot.is_multiple_of(3)
            && !self.areas.is_empty()
            && let Some(place) = self.market_trip(world, id, here, 1 + (slot / 3) as u8)
        {
            return Some(place);
        }
        let shop = self.somewhere_out(world.graph(), home, here, wants_out)?;
        // A person leaving home has no shift check below to catch a missing
        // return. An ordinary outing still needs a way back after closing.
        if self.generated_play() && here == home && !self.lines.is_empty() {
            let person = self.entities.get::<&Person>(id).ok()?;
            let stay = outing(self.building(shop)?.model).2;
            self.outing_travel(world, &person, here, shop, stay)?;
        }
        Some(shop)
    }

    fn market_trip(&self, world: &World, id: Entity, here: Entity, market: u8) -> Option<Entity> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let home = self.building(person.home)?;
        if !self.generated_play() {
            self.area_at(home.pos)?;
        }
        if !self.areas.iter().any(|a| a.market == market) {
            return None;
        }
        let tick = world.tick();
        let graph = world.graph();
        let mut candidates = Vec::new();
        for (shop, b) in self.entities.query::<(Entity, &Building)>().iter() {
            if shop != here
                && b.kind == Kind::Commercial
                && self.area_at(b.pos).is_some_and(|a| a.market == market)
                && self.market_open(shop, b, market, tick)
            {
                candidates.push((home.pos.distance_squared(b.pos).to_bits(), shop, b.model));
            }
        }
        candidates.sort_unstable_by_key(|&(d, shop, _)| (d, shop));
        if candidates.is_empty() {
            return None;
        }
        let has_room = self.shops_with_room();
        // Compare a small shortlist using the real road network in both directions.
        candidates
            .into_iter()
            .take(6)
            .filter_map(|(_, shop, model)| {
                if !has_room(shop, model) {
                    return None;
                }
                let stay = outing(model).2;
                let trip = self.outing_travel(world, &person, here, shop, stay)? + stay;
                if trip > 12. * HOUR {
                    return None;
                }
                if let Some(work) = person.work
                    && trip + self.allows(graph, &person, work, tick) + EARLY
                        > (person.shift - clock(tick)).rem_euclid(DAY)
                {
                    return None;
                }
                Some((trip, shop))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, shop)| shop)
    }

    /// The return service may be different by the time the shop visit ends.
    /// The result includes both journeys but excludes time spent inside.
    pub(super) fn outing_travel(
        &self,
        world: &World,
        person: &Person,
        here: Entity,
        out: Entity,
        stay: f32,
    ) -> Option<f32> {
        let travel = |from, to, depart| {
            if self.generated_play()
                && !self.lines.is_empty()
                && let Some(bus) = self.shopping_time(world, person, from, to, depart)
            {
                return Some(bus);
            }
            self.walk_or_drive(world, person, from, to)
        };
        let there = travel(here, out, world.tick())?;
        let back = travel(out, person.home, world.tick() + ticks(there + stay))?;
        Some(there + back)
    }

    fn walk_or_drive(
        &self,
        world: &World,
        person: &Person,
        from: Entity,
        to: Entity,
    ) -> Option<f32> {
        self.walk_time(world.graph(), from, to).or_else(|| {
            self.guessed_drive(world.graph(), &person.mind, from, to, world.tick())
                .map(|s| s * 1.2 + 5.)
        })
    }

    pub(super) fn record_work_arrival(
        &mut self,
        id: Entity,
        (from, to): (Entity, Entity),
        tick: u64,
    ) {
        if !self.generated_play()
            || !self
                .entities
                .get::<&Person>(id)
                .is_ok_and(|p| p.home == from && p.work == Some(to))
        {
            return;
        }
        if let Some((home, work)) = self.building(from).zip(self.building(to)) {
            let arrivals = &mut self.feedback.arrivals;
            while arrivals
                .front()
                .is_some_and(|(at, _, _)| tick.saturating_sub(*at) >= ticks(DAY))
            {
                arrivals.pop_front();
            }
            arrivals.push_back((tick, home.pos, work.pos));
        }
    }

    /// Count people who got in. A plan, a queue and a full shop are not visits.
    pub(super) fn record_visit(&mut self, home: Entity, shop: Entity, tick: u64, bus: bool) {
        if self.areas.is_empty() {
            return;
        }
        if let Some((a, b)) = self.building(home).zip(self.building(shop)) {
            while self
                .visits
                .front()
                .is_some_and(|v| tick.saturating_sub(v.tick) >= ticks(DAY))
            {
                self.visits.pop_front();
            }
            self.visits.push_back(Visit {
                tick,
                home: a.pos,
                shop: b.pos,
                bus,
            });
        }
    }

    /// The regular map needs only names and anchors, even in a city with thousands of trips.
    pub fn town_pins(&self) -> Value {
        Value::Array(
            self.areas
                .iter()
                .filter(|a| a.parent == 0)
                .map(|a| {
                    let p = a.pin();
                    json!({"id": a.id, "name": a.name, "x": p.x, "y": p.y})
                })
                .collect(),
        )
    }

    /// Snapshot for the planning map. Commutes are assignments, visits are arrivals.
    pub fn area_report(&self, tick: u64) -> Value {
        let mut region = region::Region::new(&self.areas);
        let mut plots = vec![];
        for (id, b) in self.entities.query::<(Entity, &Building)>().iter() {
            let area = self.area_at(b.pos);
            let open = self.market_open(id, b, area.map_or(0, |a| a.market), tick);
            region.plot(b, open, area);
            let pollution = self.pollution(id, b);
            plots.push(
                json!({"pos":b.pos.to_array(),"kind":b.kind,"taken":b.taken,"places":b.places,
                "noise":pollution.noise,"air":pollution.air,
                "open":open}),
            );
        }
        let commutes: Vec<_> = self
            .entities
            .query::<&Person>()
            .iter()
            .filter_map(|p| {
                let from = self.building(p.home)?.pos;
                let work = self.building(p.work?)?;
                region.journey(from, work.pos, Some(work.kind));
                Some([from.to_array(), work.pos.to_array()])
            })
            .collect();
        let mut bus_visits = Vec::new();
        let visits: Vec<_> = self
            .visits
            .iter()
            .filter(|v| tick.saturating_sub(v.tick) < ticks(DAY))
            .map(|v| {
                region.journey(v.home, v.shop, None);
                let pair = [v.home.to_array(), v.shop.to_array()];
                if v.bus {
                    bus_visits.push(pair);
                }
                pair
            })
            .collect();
        let arrivals = self.generated_play().then(|| {
            self.feedback
                .arrivals
                .iter()
                .filter(|(at, _, _)| tick.saturating_sub(*at) < ticks(DAY))
                .map(|(_, from, to)| [from.to_array(), to.to_array()])
                .collect::<Vec<_>>()
        });
        let plan = region.plan();
        json!({"plan":plan,"arrivals":arrivals,"region":region.report(),"areas":self.areas,"plots":plots,"commutes":commutes,"visits":visits,"busVisits":self.generated_play().then_some(bus_visits)})
    }
}

#[cfg(test)]
mod tests;
