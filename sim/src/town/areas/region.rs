//! Rebuild the comparison from the current borders when the planner opens.
use super::*;

#[derive(Default, Serialize)]
struct Settlement {
    id: u32,
    residents: u32,
    industry: u32,
    filled: u32,
    open: u32,
    #[serde(skip)]
    vacancies: u32,
    idea: Option<Value>,
}

#[derive(Default, Clone)]
struct Link {
    industry: u32,
    workers: u32,
    visits: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
enum Reason {
    Vacancies,
    Workers,
    Industry,
    Visits,
    Market,
}

pub(super) struct Region<'a> {
    residents: u32,
    jobs: u32,
    vacancies: u32,
    towns: Vec<&'a Area>,
    rows: Vec<Settlement>,
    links: Vec<Vec<Link>>,
}

impl<'a> Region<'a> {
    pub fn new(areas: &'a [Area]) -> Self {
        let towns: Vec<_> = areas.iter().filter(|a| a.parent == 0).collect();
        let rows = towns
            .iter()
            .map(|a| Settlement {
                id: a.id,
                ..Default::default()
            })
            .collect();
        let links = vec![vec![Link::default(); towns.len()]; towns.len()];
        Self {
            residents: 0,
            jobs: 0,
            vacancies: 0,
            towns,
            rows,
            links,
        }
    }

    fn index(&self, pos: Vec2) -> Option<usize> {
        self.towns.iter().position(|a| a.contains(pos))
    }

    pub fn plot(&mut self, b: &Building, open: bool, area: Option<&Area>) {
        if b.kind == Kind::Residential {
            self.residents += b.taken;
        } else {
            self.jobs += b.places;
            self.vacancies += b.places.saturating_sub(b.taken);
        }
        let Some(i) = self.index(b.pos) else { return };
        let row = &mut self.rows[i];
        if b.kind == Kind::Residential {
            row.residents += b.taken;
            return;
        }
        if b.kind == Kind::Production {
            row.industry += b.places;
            row.filled += b.taken;
        }
        row.vacancies += b.places.saturating_sub(b.taken);
        // District shops may specialise in a different product.
        if open && area.is_some_and(|a| a.parent == 0) {
            row.open += 1;
        }
    }

    pub fn plan(&self) -> Option<String> {
        if self.residents == 0 || self.jobs == 0 || self.towns.len() > 1 {
            return None;
        }
        let start = match self.towns.first() {
            Some(town) => format!("Use New town again outside {}.", town.name),
            None => "Use New town to paint each settlement separately.".into(),
        };
        let idea = if self.vacancies > 0 {
            format!(
                "Vacant jobs across the map: {} of {}. Try building a village of homes near those workplaces.",
                self.vacancies, self.jobs
            )
        } else {
            format!(
                "All {} jobs are filled. Give your {} residents a reason to visit a new village. Try a Food market with a staffed small shop and grain deliveries.",
                self.jobs, self.residents
            )
        };
        Some(format!(
            "{idea} Link both centres with a two-way road. {start} After a game day, check “Across the border” for job assignments and shop arrivals."
        ))
    }

    pub fn journey(&mut self, from: Vec2, to: Vec2, work: Option<Kind>) {
        let (Some(i), Some(j)) = (self.index(from), self.index(to)) else {
            return;
        };
        let link = &mut self.links[i][j];
        if let Some(kind) = work {
            link.workers += 1;
            link.industry += u32::from(kind == Kind::Production);
        } else {
            link.visits += 1;
        }
    }

    // Prefer an unvisited market, then confirmed visits, assignments and vacancies.
    fn idea(&self, i: usize) -> Option<Value> {
        let (kind, count, j) = self
            .rows
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(j, row)| {
                let link = &self.links[i][j];
                let (kind, count) = if row.open > 0 && link.visits == 0 {
                    (Reason::Market, row.open)
                } else if link.visits > 0 {
                    (Reason::Visits, link.visits)
                } else if link.industry > 0 {
                    (Reason::Industry, link.industry)
                } else if link.workers > 0 {
                    (Reason::Workers, link.workers)
                } else {
                    (Reason::Vacancies, row.vacancies)
                };
                (kind, count, j)
            })
            .max()?;
        if count == 0 {
            return None;
        }
        let target = self.towns[j];
        let name = &target.name;
        let text = match kind {
            Reason::Market => format!(
                "{name} has an open market but no recorded shop visits from here in the last game day. Is there time for a round trip?"
            ),
            Reason::Industry => format!(
                "Residents assigned to industry in {name}: {count}. Check for queues at shift change. Assignments don’t confirm trips."
            ),
            Reason::Workers => {
                format!(
                    "Residents assigned jobs in {name}: {count}. Check both directions at rush hour. Assignments don’t confirm trips."
                )
            }
            Reason::Visits => format!(
                "Shop arrivals in {name} from homes here in the last game day: {count}. Check the traffic overlay for delays along the way."
            ),
            Reason::Vacancies => {
                format!(
                    "Unfilled jobs in {name}: {count}. Try linking homes here to those workplaces by road in both directions."
                )
            }
        };
        Some(json!({"target":target.id,"kind":kind,"count":count,"text":text}))
    }

    pub fn report(mut self) -> Value {
        for i in 0..self.rows.len() {
            if self.rows[i].residents > 0 {
                self.rows[i].idea = self.idea(i);
            }
        }
        json!(self.rows)
    }
}

impl Town {
    pub fn planning_report(&self, world: &World) -> Value {
        let mut report = self.area_report(world.tick());
        if self.generated_play() && !report["plan"].is_null() {
            let opportunity = self.opportunity(world);
            report["plan"] = json!(opportunity.as_ref().map(|(text, _)| text));
            report["focus"] = json!(opportunity.map(|(_, pos)| pos.to_array()));
        }
        report
    }

    // Only look outside an existing town. Try a short list when the planner opens.
    fn opportunity(&self, world: &World) -> Option<(String, Vec2)> {
        let mut sites = Vec::new();
        for (id, b) in self.entities.query::<(Entity, &Building)>().iter() {
            if !b.model.has_jobs() || self.area_at(b.pos).is_some() {
                continue;
            }
            let market = (1..=3).find(|&m| self.market_open(id, b, m, world.tick()));
            if market.is_some() || b.taken < b.places {
                sites.push((market.is_none(), id, market));
            }
        }
        sites.sort_unstable();
        for (_, site, market) in sites.into_iter().take(6) {
            let b = self.building(site)?;
            let mut homes: Vec<_> = self
                .entities
                .query::<(Entity, &Person)>()
                .iter()
                .filter_map(|(id, p)| {
                    let home = self.building(p.home)?;
                    Some((home.pos.distance_squared(b.pos).to_bits(), p.home, id))
                })
                .collect();
            homes.sort_unstable();
            homes.dedup_by_key(|row| row.1);
            for (_, home, id) in homes.into_iter().take(4) {
                let p = self.entities.get::<&Person>(id).ok()?;
                let travel = if market.is_some() {
                    self.outing_travel(world, &p, home, site, outing(b.model).2)
                } else {
                    // A shopping bus alone cannot give a worker a route to a job.
                    self.walk_or_drive(world, &p, home, site)
                        .zip(self.walk_or_drive(world, &p, site, home))
                        .map(|(out, back)| out + back)
                };
                let Some(trip) = travel else { continue };
                let reason = if let Some(m) = market {
                    if trip + outing(b.model).2 > 12. * HOUR {
                        continue;
                    }
                    let name = ["Food market", "Craft market", "Tool market"][m as usize - 1];
                    format!("This staffed shop has fresh supplies for a {name}.")
                } else {
                    if trip + WORKDAY > DAY {
                        continue;
                    }
                    let count = b.places - b.taken;
                    let jobs = if count == 1 { "job" } else { "jobs" };
                    format!(
                        "{} · {count} vacant {jobs}. Consider homes nearby.",
                        b.model.spec().name
                    )
                };
                return Some((
                    format!(
                        "{reason} About {:.0} game minutes there and back from a nearby home. Naming a town is optional.",
                        trip / MINUTE
                    ),
                    b.pos,
                ));
            }
        }
        None
    }
}
