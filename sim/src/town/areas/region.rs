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
    Market,
}

pub(super) struct Region<'a> {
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
        Self { towns, rows, links }
    }

    fn index(&self, pos: Vec2) -> Option<usize> {
        self.towns.iter().position(|a| a.contains(pos))
    }

    pub fn plot(&mut self, b: &Building, open: bool, area: Option<&Area>) {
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

    // Prefer a live destination without recent visits, then the largest
    // industrial commute, other shared jobs and finally unfilled posts.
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
                "Residents working in industry in {name}: {count}. Follow their route at shift change."
            ),
            Reason::Workers => {
                format!("Residents with jobs in {name}: {count}. Check their route at rush hour.")
            }
            Reason::Vacancies => {
                format!("Unfilled jobs in {name}: {count}. Could residents reach them from here?")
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
