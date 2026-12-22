//! What the sound of the town follows. The phones own the recordings and the
//! clock. See `app/src/audio/street.ts`.
//!
//! News from residents needs nothing here: a writer who is new in
//! `ResidentMail::open` rings the letter bell, and a new `LetterThanks` the
//! chime. The first mail after a load is not news.
use crate::Game;
use sim_wasm::Sim;

/// How far from the middle of the view a building is still heard, m.
const NEAR: f32 = 100.;

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StreetSound {
    /// The door of a home.
    Door,
    /// Steps outside a shop.
    Steps,
    /// The machines of an industry.
    Mill,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct StreetVoice {
    pub sound: StreetSound,
    /// From −0.5 at the left edge of the view to 0.5 at the right.
    pub pan: f32,
}

/// The voice of the open building nearest to the middle of the view.
fn voice(sim: &Sim, left: f32, top: f32, right: f32, bottom: f32) -> Option<StreetVoice> {
    let (cx, cy) = ((left + right) / 2., (top + bottom) / 2.);
    let closed = sim.closed_buildings();
    let mut nearest = NEAR;
    let mut heard = None;
    for (i, &[x, y, _, model, ..]) in sim.buildings().as_chunks::<6>().0.iter().enumerate() {
        let inside = (left..=right).contains(&x) && (top..=bottom).contains(&y);
        let sound = match sim_wasm::model_kind(model as usize) {
            0 => StreetSound::Door,
            1 => StreetSound::Steps,
            3 => StreetSound::Mill,
            // Offices are quiet.
            _ => continue,
        };
        let distance = (x - cx).hypot(y - cy);
        if inside && distance < nearest && !closed.contains(&(i as u32)) {
            nearest = distance;
            heard = Some(StreetVoice {
                sound,
                pan: (x - cx) / (right - left),
            });
        }
    }
    heard
}

#[uniffi::export]
impl Game {
    /// Rows of `TownMap::buildings` that have closed for lack of workers.
    pub fn closed_buildings(&self) -> Vec<u32> {
        self.0.lock().unwrap().sim.closed_buildings()
    }

    /// The building to hear in this part of the map, in metres. None if none
    /// is near enough to the middle.
    pub fn street_voice(
        &self,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    ) -> Option<StreetVoice> {
        voice(&self.0.lock().unwrap().sim, left, top, right, bottom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classic_town;

    #[test]
    fn the_nearest_open_building_has_the_voice_of_its_kind() {
        let game = classic_town(Some("freight".into())).unwrap();
        let rows = game.map().buildings;
        let mut heard = 0;
        for &[x, y, _, model, ..] in rows.as_chunks::<6>().0 {
            let sound = match sim_wasm::model_kind(model as usize) {
                0 => StreetSound::Door,
                1 => StreetSound::Steps,
                3 => StreetSound::Mill,
                _ => continue,
            };
            heard += 1;
            let voice = game
                .street_voice(x - 50., y - 50., x + 50., y + 50.)
                .unwrap();
            assert_eq!(voice.sound, sound);
            assert!(voice.pan.abs() < 1e-5);
        }
        assert!(heard > 2);
        // `closed_buildings` can only be empty: a placed workplace stays open.
        assert!(game.closed_buildings().is_empty());
        // A view that moves right hears the same home from its left.
        let &[x, y, ..] = &rows.as_chunks::<6>().0[0];
        let left = game
            .street_voice(x - 40., y - 50., x + 60., y + 50.)
            .unwrap();
        assert!((left.pan + 0.1).abs() < 1e-5, "{left:?}");
        assert!(game.street_voice(-900., -900., -800., -800.).is_none());
    }
}
