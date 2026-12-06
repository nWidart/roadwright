//! Letters from residents, for the page: the open letters with where to
//! pin them, the writer of one for the inspector with their usual way to
//! work, and the thanks for those answered. The rules are in
//! `sim::town::letters`.

use sim::budget::FOR_A_LETTER;
use sim::town::{MOST_LETTERS, QUICK_DRIVES};
use wasm_bindgen::prelude::*;

use crate::{Selected, Sim};

/// How many numbers `Sim::letters` gives for each letter.
const FLOATS_PER_LETTER: usize = 14;
/// How many numbers `Sim::thanks` gives for each thank-you.
const FLOATS_PER_THANKS: usize = 4;

/// How many numbers `Sim::letters` gives for each letter.
#[wasm_bindgen]
pub fn floats_per_letter() -> usize {
    FLOATS_PER_LETTER
}

/// How many numbers `Sim::thanks` gives for each thank-you.
#[wasm_bindgen]
pub fn floats_per_thanks() -> usize {
    FLOATS_PER_THANKS
}

/// The most letters that are open at once.
#[wasm_bindgen]
pub fn most_letters() -> usize {
    MOST_LETTERS
}

/// How many quick drives to work running, by its writer, answer a letter.
#[wasm_bindgen]
pub fn letter_quick_drives() -> u32 {
    QUICK_DRIVES
}

/// The metres of road an answered letter pays.
#[wasm_bindgen]
pub fn letter_pays() -> u32 {
    FOR_A_LETTER
}

#[wasm_bindgen]
impl Sim {
    /// The open letters, oldest first. For each:
    ///
    /// - the number of its writer, the same for as long as the letter is
    ///   open: `pick_letter` takes it;
    /// - x, y of the middle of the writer's home;
    /// - x, y of the middle of their place of work;
    /// - x, y of the middle of the slow stretch of their usual way to work,
    ///   or of their home if that way is no longer there;
    /// - the number of the model of their place of work;
    /// - how many times as long as on empty roads the drive to work took
    ///   that the letter was written after, and how long that was, s;
    /// - how long their latest drive to work took, s;
    /// - how many of their drives to work since, running up to the latest,
    ///   were quick: `letter_quick_drives()` answer the letter;
    /// - how many others take the slow stretch on their usual way to work;
    /// - 1 if what held the writer up most was the wait to pull out of
    ///   their drive, and the slow stretch is the lane they pull out into;
    ///   else 0.
    pub fn letters(&self) -> Vec<f32> {
        let letters = self.town.letters(self.world.graph(), self.world.tick());
        let laid_out = |letter: &sim::town::OpenLetter| -> [f32; FLOATS_PER_LETTER] {
            let stretch = letter.stretch.unwrap_or(letter.home);
            [
                letter.writer.id() as f32,
                letter.home.x,
                letter.home.y,
                letter.work_at.x,
                letter.work_at.y,
                stretch.x,
                stretch.y,
                letter.work.index() as f32,
                letter.times,
                letter.seconds,
                letter.latest,
                letter.quick as f32,
                letter.shared_by as f32,
                f32::from(u8::from(letter.at_the_drive)),
            ]
        };
        letters.iter().flat_map(laid_out).collect()
    }

    /// What each open letter says, in the order of `letters()`.
    pub fn letter_notes(&self) -> Vec<String> {
        let letters = self.town.letters(self.world.graph(), self.world.tick());
        letters.iter().map(|letter| letter.said()).collect()
    }

    /// Picks the writer of an open letter for the inspector, by the number
    /// that `letters()` gives: `inspect`, `inspect_marks` and
    /// `inspect_usual_way` then tell of them. Returns whether there is
    /// such a letter.
    pub fn pick_letter(&mut self, writer: u32) -> bool {
        let letters = self.town.letters(self.world.graph(), self.world.tick());
        let found = letters.iter().find(|letter| letter.writer.id() == writer);
        if let Some(letter) = found {
            self.selected = Some(Selected::Person(letter.writer));
        }
        found.is_some()
    }

    /// The way the person picked usually takes to work, from their drive
    /// to that of their work, as x, y pairs. Empty if nobody is picked,
    /// they have no job or have never driven there, or the roads of that
    /// way are gone.
    pub fn inspect_usual_way(&self) -> Vec<f32> {
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        (self.town.usual_way(self.world.graph(), person)).map_or_else(Vec::new, |line| {
            line.iter().flat_map(|point| [point.x, point.y]).collect()
        })
    }

    /// The thanks for the letters answered over the last day, oldest
    /// first. For each: x, y of the middle of the writer's home, the
    /// metres of road it paid, none with free build on, and how much of
    /// its day is left, from 1 just after the answer to 0.
    pub fn thanks(&self) -> Vec<f32> {
        let tick = self.world.tick();
        let thanks = self.town.thanks(tick);
        let laid_out = |thanks: &sim::town::Thanks| -> [f32; FLOATS_PER_THANKS] {
            [
                thanks.home.x,
                thanks.home.y,
                thanks.paid as f32,
                thanks.left(tick),
            ]
        };
        thanks.iter().flat_map(laid_out).collect()
    }

    /// What each of the thanks says, in the order of `thanks()`.
    pub fn thanks_notes(&self) -> Vec<String> {
        let thanks = self.town.thanks(self.world.tick());
        thanks.iter().map(|thanks| thanks.said()).collect()
    }
}

#[cfg(test)]
mod tests {
    use sim::town::DAY;
    use sim::world::DT;

    use super::*;

    /// The steps in a day.
    const STEPS_A_DAY: usize = (DAY / DT) as usize;

    /// A hamlet with a road and two factories of the player's, stepped
    /// until someone writes about their drive to work: the town grows,
    /// and the early shift fills its lanes.
    fn with_a_letter() -> Sim {
        let mut sim = Sim::new();
        let (reach, speed) = (6.0, 8.0);
        assert!(!sim.road_click(400.0, 500.0, reach, false, false, speed));
        assert!(sim.road_click(520.0, 560.0, reach, false, false, speed));
        sim.road_stop();
        assert!(sim.build_place(430.0, 534.0, 4));
        assert!(sim.build_place(470.0, 526.0, 4));
        sim.build_end();
        for _ in 0..8 * STEPS_A_DAY {
            if !sim.letters().is_empty() {
                return sim;
            }
            sim.step();
        }
        panic!("no letter in eight days");
    }

    #[test]
    fn the_page_is_told_of_a_letter_and_shown_its_writer_with_their_way_to_work() {
        let mut sim = with_a_letter();
        assert!(sim.thanks().is_empty() && sim.thanks_notes().is_empty());
        let letters = sim.letters();
        assert_eq!(letters.len(), floats_per_letter());
        let notes = sim.letter_notes();
        assert_eq!(notes.len(), 1);

        let [writer, home_x, home_y, work_x, work_y] = letters[..5] else {
            panic!("five numbers");
        };
        let (stretch_x, stretch_y, model) = (letters[5], letters[6], letters[7]);
        let (times, seconds, latest, quick) = (letters[8], letters[9], letters[10], letters[11]);
        let (shared_by, at_the_drive) = (letters[12], letters[13]);
        let work = crate::model_name(model as usize).to_lowercase();
        assert!(["workshop", "factory"].contains(&work.as_str()), "{work}");
        assert!(times >= 2.5 && seconds > 0.0 && latest == seconds && quick == 0.0);
        assert!(shared_by >= 1.0 && [0.0, 1.0].contains(&at_the_drive));
        // The slow stretch is on a road, away from the home.
        assert!(sim.road_at(stretch_x, stretch_y, 6.0) >= 0);
        assert!((stretch_x, stretch_y) != (home_x, home_y));
        let said = format!("my drive to the {work} takes {times:.1} times as long");
        assert!(notes[0].contains(&said), "{}", notes[0]);

        // A click on the letter picks its writer.
        assert!(!sim.pick_letter(writer as u32 + 1000));
        assert!(sim.inspect().is_empty() && sim.inspect_usual_way().is_empty());
        assert!(sim.pick_letter(writer as u32));
        let name = notes[0].split(':').next().unwrap();
        assert!(sim.inspect().starts_with(name), "{}", sim.inspect());
        let marks = sim.inspect_marks();
        let mark = |kind: f32| {
            let found = marks.chunks(3).find(|mark| mark[2] == kind);
            found.map(|mark| (mark[0], mark[1]))
        };
        assert_eq!(mark(crate::MARK_HOME), Some((home_x, home_y)));
        assert_eq!(mark(crate::MARK_WORK), Some((work_x, work_y)));
        // Their usual way runs from by their home to by their work.
        let way = sim.inspect_usual_way();
        assert!(way.len() >= 4 && way.len().is_multiple_of(2));
        let apart = |at: &[f32], x: f32, y: f32| (at[0] - x).hypot(at[1] - y);
        assert!(apart(&way[..2], home_x, home_y) < 30.0);
        assert!(apart(&way[way.len() - 2..], work_x, work_y) < 40.0);
    }

    #[test]
    fn an_answered_letter_pays_the_crew_and_the_page_is_told_the_thanks() {
        let mut sim = with_a_letter();
        let letters = sim.letters();
        let (home_x, home_y) = (letters[1], letters[2]);
        let name = sim.letter_notes()[0].split(':').next().unwrap().to_string();
        let work = crate::model_name(letters[7] as usize).to_lowercase();
        // The factories come down, and every home but the writer's: the
        // town is a quiet hamlet again, with nothing to grow for.
        for building in sim.buildings().chunks(4) {
            let (at, model) = ((building[0], building[1]), building[3]);
            if model == 4.0 || (model <= 2.0 && at != (home_x, home_y)) {
                assert!(sim.demolish_building(at.0, at.1));
            }
        }
        assert_eq!(sim.letters().len(), floats_per_letter());

        let mut before = sim.budget();
        for _ in 0..6 * STEPS_A_DAY {
            sim.step();
            if !sim.thanks().is_empty() {
                break;
            }
            before = sim.budget();
        }
        // The step that answered it paid the crew, and the letter is gone.
        assert_eq!(sim.budget() - before, letter_pays() as i32);
        assert!(sim.letters().is_empty() && sim.letter_notes().is_empty());
        let thanks = sim.thanks();
        assert_eq!(thanks.len(), floats_per_thanks());
        assert_eq!(thanks[..3], [home_x, home_y, letter_pays() as f32]);
        assert_eq!(thanks[3], 1.0);
        let notes = sim.thanks_notes();
        let said = format!("{name}: thank you. My drive to the {work} is back to ");
        assert!(notes.len() == 1 && notes[0].starts_with(&said), "{notes:?}");

        // It fades over a day and is then gone.
        sim.step();
        assert!(sim.thanks()[3] < 1.0);
        for _ in 0..STEPS_A_DAY {
            sim.step();
        }
        assert!(sim.thanks().is_empty() && sim.thanks_notes().is_empty());
    }
}
