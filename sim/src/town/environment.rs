//! Building fields for regular generated towns. Keep the saved, fixed
//! neighbourhood readings intact for games using the original rules.

use super::*;

/// Idle yards still have a background effect. Full production needs
/// everyone on site and, for a processor, material to work on.
const IDLE: f32 = 0.2;
/// The most satisfaction that a home can lose to the air and to noise. The
/// phones paint both layers up to here.
pub const AIR_CAP: f64 = 0.45;
pub const NOISE_CAP: f64 = 0.35;

pub(super) fn falloff(distance: f32, radius: f32) -> f32 {
    if distance >= radius {
        return 0.;
    }
    let t = ((distance / radius - 0.25) / 0.75).max(0.);
    1. - t * t * (3. - 2. * t)
}

#[derive(Default, Debug)]
pub(super) struct Fields {
    sources: Vec<Influence>,
    // Index into sources, and the distance from the plot. Only rebuild
    // these pairs on edits, changes of mode and loading a town.
    nearby: HashMap<Entity, Vec<(usize, f32)>>,
    producers: Vec<usize>,
    pub next_shift: u64,
}

#[derive(Default)]
pub(super) struct Pollution {
    pub air: f32,
    pub noise: f32,
    pub loudest: f32,
    pub work: Option<Model>,
}

impl Pollution {
    pub fn legacy(b: &Building) -> Self {
        let noise = b.work_noise();
        Self {
            air: b.air_pollution,
            noise,
            loudest: noise,
            work: b.noisy_work,
        }
    }

    pub fn at<'a>(sources: impl Iterator<Item = (&'a Influence, f32)>) -> Self {
        let mut total = Self::default();
        for (source, distance) in sources {
            let (air, noise) = source.at(distance);
            total.air += air;
            total.noise += noise;
            if noise > total.loudest {
                total.loudest = noise;
                total.work = Some(source.model);
            }
        }
        total.air = total.air.min(1.);
        total.noise = total.noise.min(1.);
        total
    }

    pub fn home_costs(&self, road: f32) -> (f32, f32) {
        (
            self.air.min(AIR_CAP as f32),
            (road + self.noise).min(NOISE_CAP as f32),
        )
    }
}

impl Influence {
    pub(super) fn at(&self, distance: f32) -> (f32, f32) {
        let amount = |(strength, radius)| strength * falloff(distance, radius);
        (amount(self.air), amount(self.noise))
    }
}

impl Town {
    pub(super) fn rebuild_fields(&mut self) {
        if !self.generated_play() {
            self.exposure.fields = Fields::default();
            return;
        }
        self.index_fields(self.influences(None));
    }

    pub(super) fn index_fields(&mut self, mut sources: Vec<Influence>) {
        // ECS iteration order can change on load. Sum in the same order
        // in the worker, the preview and the running town.
        sources.sort_by_key(|s| s.id);
        let mut fields = Fields {
            sources,
            ..Fields::default()
        };
        for (index, source) in fields.sources.iter().enumerate() {
            if source.model.spec().kind == Kind::Production {
                fields.producers.push(index);
            }
        }
        for (id, b) in self.entities.query::<(Entity, &Building)>().iter() {
            for (index, source) in fields.sources.iter().enumerate() {
                let radius = source.air.1.max(source.noise.1);
                let d2 = source.pos.distance_squared(b.pos);
                if source.id != id && d2 < radius * radius {
                    fields
                        .nearby
                        .entry(id)
                        .or_default()
                        .push((index, d2.sqrt()));
                }
            }
        }
        self.exposure.fields = fields;
        self.refresh_activity();
    }

    pub(super) fn refresh_activity(&mut self) {
        if self.exposure.fields.producers.is_empty() {
            return;
        }
        // An early arrival can start work, or a full shift end, without
        // anyone changing place. Schedule just the next such change.
        let mut next_shift = u64::MAX;
        let mut staff = HashMap::<Entity, u32>::new();
        for person in self.entities.query::<&Person>().iter() {
            if let Some(at) = self.working_at(person) {
                *staff.entry(at).or_default() += 1;
            }
            if let Place::At(at) = person.place
                && person.work == Some(at)
                && let Some(start) = person.bound_for
            {
                for boundary in [start, start.saturating_add(ticks(WORKDAY))] {
                    if boundary > self.staff_tick {
                        next_shift = next_shift.min(boundary);
                    }
                }
            }
        }
        let fields = &mut self.exposure.fields;
        fields.next_shift = next_shift;
        for &index in &fields.producers {
            let source = &mut fields.sources[index];
            let spec = source.model.spec();
            let b = self.entities.get::<&Building>(source.id).unwrap();
            let fraction = if spec.processes() && b.stock.0 == 0 {
                0.
            } else {
                let present = staff.get(&source.id).copied().unwrap_or_default();
                present.min(b.taken).min(b.places) as f32 / b.places.max(1) as f32
            };
            let activity = IDLE + (1. - IDLE) * fraction;
            source.air.0 = spec.air_pollution.0 * activity;
            source.noise.0 = spec.noise_pollution.0 * activity;
        }
    }

    pub(super) fn neighbours(&self, id: Entity) -> impl Iterator<Item = (&Influence, f32)> {
        let fields = &self.exposure.fields;
        fields
            .nearby
            .get(&id)
            .into_iter()
            .flatten()
            .map(|&(index, distance)| (&fields.sources[index], distance))
    }

    pub(super) fn pollution(&self, id: Entity, b: &Building) -> Pollution {
        if self.generated_play() {
            Pollution::at(self.neighbours(id))
        } else {
            Pollution::legacy(b)
        }
    }

    pub(super) fn preview_sources(&self, except: Option<Entity>) -> Vec<Influence> {
        if self.generated_play() {
            self.exposure
                .fields
                .sources
                .iter()
                .filter(|s| Some(s.id) != except)
                .copied()
                .collect()
        } else {
            self.influences(except)
        }
    }

    /// Building centres, then current air strength and radius, noise strength and radius.
    pub fn environment_sources(&self) -> Vec<f32> {
        self.exposure
            .fields
            .sources
            .iter()
            .flat_map(|s| [s.pos.x, s.pos.y, s.air.0, s.air.1, s.noise.0, s.noise.1])
            .collect()
    }
}
