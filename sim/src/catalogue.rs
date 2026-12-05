//! What can be built in a town: three kinds of building, and a few models of
//! each that differ in size and in what they do for the town.

use glam::Vec2;

/// What a building is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Homes,
    Work,
    Leisure,
}

/// A building that can be put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    Cottage,
    Terrace,
    Flats,
    Workshop,
    Factory,
    Offices,
    Park,
    Cafe,
    SportsGround,
}

/// What there is to know about a model before it is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub kind: Kind,
    /// How much of the road it takes up, m.
    pub width: f32,
    /// How far back from the road it goes, m.
    pub depth: f32,
    /// The people who can live there, the jobs, or the room for visitors.
    pub places: u32,
    /// What it does for the town, a few words each.
    pub facts: &'static [&'static str],
}

impl Model {
    /// Every model: homes, then work, then leisure.
    pub const ALL: [Model; 9] = [
        Model::Cottage,
        Model::Terrace,
        Model::Flats,
        Model::Workshop,
        Model::Factory,
        Model::Offices,
        Model::Park,
        Model::Cafe,
        Model::SportsGround,
    ];

    /// Where the model is in `ALL`.
    pub fn index(self) -> usize {
        Model::ALL
            .iter()
            .position(|&model| model == self)
            .expect("every model is listed")
    }

    pub fn spec(self) -> Spec {
        let spec = |name, kind, (width, depth), places, facts| Spec {
            name,
            kind,
            width,
            depth,
            places,
            facts,
        };
        match self {
            Model::Cottage => spec(
                "Cottage",
                Kind::Homes,
                (10.0, 10.0),
                3,
                &["3 people", "Garden: happier at home"],
            ),
            Model::Terrace => spec(
                "Terrace",
                Kind::Homes,
                (16.0, 10.0),
                6,
                &["6 people", "Twice the people of a cottage"],
            ),
            Model::Flats => spec(
                "Flats",
                Kind::Homes,
                (16.0, 14.0),
                16,
                &["16 people", "Most people on the least road"],
            ),
            Model::Workshop => spec(
                "Workshop",
                Kind::Work,
                (12.0, 10.0),
                6,
                &["6 jobs", "Shifts all round the clock"],
            ),
            Model::Factory => spec(
                "Factory",
                Kind::Work,
                (28.0, 20.0),
                30,
                &[
                    "30 jobs",
                    "One early shift: a rush hour",
                    "Noisy for homes within 70 m",
                ],
            ),
            Model::Offices => spec(
                "Offices",
                Kind::Work,
                (16.0, 16.0),
                16,
                &["16 jobs", "Flexible hours: a softer rush"],
            ),
            Model::Park => spec(
                "Park",
                Kind::Leisure,
                (24.0, 20.0),
                0,
                &["Homes within 120 m are happy", "Nobody drives here"],
            ),
            Model::Cafe => spec(
                "Café",
                Kind::Leisure,
                (10.0, 10.0),
                8,
                &["Fun for 8 at a time", "Short visits"],
            ),
            Model::SportsGround => spec(
                "Sports ground",
                Kind::Leisure,
                (30.0, 24.0),
                40,
                &["Fun for 40 at a time", "Fun that lasts longer"],
            ),
        }
    }

    /// Width along the road and depth back from it, m.
    pub fn size(self) -> Vec2 {
        let spec = self.spec();
        Vec2::new(spec.width, spec.depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_three_models_of_each_kind_in_order() {
        let kinds: Vec<Kind> = Model::ALL.iter().map(|model| model.spec().kind).collect();
        let three = |kind| [kind; 3];
        let expected = [three(Kind::Homes), three(Kind::Work), three(Kind::Leisure)].concat();
        assert_eq!(kinds, expected);
        for (index, model) in Model::ALL.into_iter().enumerate() {
            assert_eq!(model.index(), index);
            assert!(!model.spec().facts.is_empty());
        }
    }
}
