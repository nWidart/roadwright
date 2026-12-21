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
    /// The open letters, oldest first. `letter_notes` then says what each
    /// says, and `pick_letter` picks the writer of one by its place in
    /// this list. For each:
    ///
    /// - x, y of the middle of the writer's home;
    /// - x, y of the middle of their place of work;
    /// - x, y of the pin (home for noise, work for delivery or access),
    ///   for a slow drive the middle of the slow stretch of their usual way to work,
    ///   or of their home while the roads do not make that way: just
    ///   after a change to a road of it, until the next step;
    /// - the number of the model of their place of work;
    /// - how many times as long as on empty roads the drive to work took
    ///   that the letter was written after, and how long that was, s;
    /// - how long their latest drive to work took, s;
    /// - how many of their drives to work since, running up to the latest,
    ///   were quick: `letter_quick_drives()` answer the letter;
    /// - how many others take the slow stretch on their usual way to work,
    ///   0 while there is no such stretch;
    /// - 1 if what held the writer up most was the wait to pull out of
    ///   their drive, and the slow stretch is the lane they pull out into;
    ///   else 0;
    /// - 1 for a blocked trip, to show both ends of the drive.
    pub fn letters(&mut self) -> Vec<f32> {
        let letters = self.town.letters(self.world.graph(), self.world.tick());
        self.letter_writers = letters.iter().map(|letter| letter.writer).collect();
        self.letter_notes = letters.iter().map(|letter| letter.said()).collect();
        let laid_out = |letter: &sim::town::OpenLetter| -> [f32; FLOATS_PER_LETTER] {
            let pin = letter.pin();
            [
                letter.home.x,
                letter.home.y,
                letter.work_at.x,
                letter.work_at.y,
                pin.x,
                pin.y,
                letter.work.index() as f32,
                letter.times,
                letter.seconds,
                letter.latest,
                letter.quick as f32,
                letter.shared_by as f32,
                f32::from(u8::from(letter.at_the_drive)),
                f32::from(u8::from(letter.blocked_trip())),
            ]
        };
        letters.iter().flat_map(laid_out).collect()
    }

    /// What each letter says that `letters` last gave, in the same order.
    pub fn letter_notes(&self) -> Vec<String> {
        self.letter_notes.clone()
    }

    /// Live advice for the selected writer. Slow drives use the usual count.
    pub fn letter_help(&self) -> String {
        match self.selected {
            Some(Selected::Person(writer)) => self.town.letter_help(&self.world, writer),
            _ => String::new(),
        }
    }

    /// Picks the writer of a letter for the inspector, by the place of the
    /// letter in the list that `letters` last gave: `inspect`,
    /// `inspect_marks` and `inspect_usual_way` then tell of them. Returns
    /// whether that letter is still open.
    pub fn pick_letter(&mut self, place: usize) -> bool {
        let writer = self.letter_writers.get(place).copied();
        let open = writer.filter(|&writer| self.town.has_letter(writer));
        if let Some(writer) = open {
            self.selected = Some(Selected::Person(writer));
        }
        open.is_some()
    }

    /// The last observed load behind a noise letter, from supplier to buyer.
    pub fn inspect_noise_route(&self) -> Vec<f32> {
        let Some(Selected::Person(writer)) = self.selected else {
            return Vec::new();
        };
        self.town
            .noise_route(self.world.graph(), writer)
            .into_iter()
            .flatten()
            .flat_map(|point| [point.x, point.y])
            .collect()
    }

    /// The way the person picked usually takes to work, from their drive
    /// to that of their work, as x, y pairs. Empty if nobody is picked,
    /// they have no job or have never driven there, or the roads do not
    /// make that way.
    pub fn inspect_usual_way(&self) -> Vec<f32> {
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        (self.town.usual_way(self.world.graph(), person)).map_or_else(Vec::new, |line| {
            line.iter().flat_map(|point| [point.x, point.y]).collect()
        })
    }

    /// The thanks for the letters answered over the last day, oldest
    /// first. `thanks_notes` then says what each says. For each: x, y of
    /// the middle of the writer's home, the metres of road it paid, none
    /// with free build on, and how much of its day is left, from 1 just
    /// after the answer to 0.
    pub fn thanks(&mut self) -> Vec<f32> {
        let tick = self.world.tick();
        let thanks = self.town.thanks(tick);
        self.thanks_notes = thanks.iter().map(|thanks| thanks.said()).collect();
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

    /// What each of the thanks says that `thanks` last gave, in the same
    /// order.
    pub fn thanks_notes(&self) -> Vec<String> {
        self.thanks_notes.clone()
    }
}

// Native callers need stable IDs and advice without changing the selection.
impl Sim {
    pub fn letter_counts(&self) -> (usize, usize) {
        self.town.letter_counts(self.tick())
    }

    pub fn open_letters(&self) -> impl Iterator<Item = (sim::town::OpenLetter, String)> {
        self.town
            .letters(self.world.graph(), self.tick())
            .into_iter()
            .map(|letter| (letter, self.town.letter_help(&self.world, letter.writer)))
    }

    pub fn active_thanks(&self) -> Vec<sim::town::Thanks> {
        self.town.thanks(self.tick())
    }

    pub fn inspected_writer(&self) -> Option<String> {
        match self.selected {
            Some(Selected::Person(id)) if self.town.has_letter(id) => {
                Some(id.to_bits().get().to_string())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use sim::town::DAY;
    use sim::world::DT;

    use super::*;

    /// The steps in a day.
    const STEPS_A_DAY: usize = (DAY / DT) as usize;

    /// A hamlet with a road, four blocks of flats and two offices of the
    /// player's, stepped until someone writes about their drive to work:
    /// the town grows, and the early shift fills its lanes.
    fn with_a_letter() -> Sim {
        let mut sim = crate::tests::hamlet_sim();
        sim.unlock_everything();
        let (reach, speed) = (6.0, 8.0);
        assert!(!sim.road_click(400.0, 500.0, reach, false, false, speed));
        assert!(sim.road_click(560.0, 560.0, reach, false, false, speed));
        sim.road_stop();
        assert!(sim.build_place(90.0, 535.0, 2));
        assert!(sim.build_place(200.0, 500.0, 2));
        assert!(sim.build_place(330.0, 465.0, 2));
        assert!(sim.build_place(175.0, 420.0, 2));
        assert!(sim.build_place(470.0, 560.0, 8));
        assert!(sim.build_place(490.0, 505.0, 8));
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

        let [home_x, home_y, work_x, work_y] = letters[..4] else {
            panic!("four numbers");
        };
        let (stretch_x, stretch_y, model) = (letters[4], letters[5], letters[6]);
        let (times, seconds, latest, quick) = (letters[7], letters[8], letters[9], letters[10]);
        let (shared_by, at_the_drive) = (letters[11], letters[12]);
        let work = crate::model_name(model as usize).to_lowercase();
        assert!(
            ["small office", "medium office", "large office"].contains(&work.as_str()),
            "{work}"
        );
        assert!(times >= 2.5 && seconds > 0.0 && latest == seconds && quick == 0.0);
        assert!(shared_by >= 1.0 && [0.0, 1.0].contains(&at_the_drive));
        // The slow stretch is on a road, away from the home.
        assert!(sim.road_at(stretch_x, stretch_y, 6.0) >= 0);
        assert!((stretch_x, stretch_y) != (home_x, home_y));
        let said = format!("my drive to the {work} takes {times:.1} times as long");
        assert!(notes[0].contains(&said), "{}", notes[0]);

        // A click on the letter picks its writer, by its place in the list.
        assert!(!sim.pick_letter(1));
        assert!(sim.inspect().is_empty() && sim.inspect_usual_way().is_empty());
        assert!(sim.pick_letter(0));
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

        // The writer's home comes down, and the page has not read the
        // list again: the place in it names nobody, whoever comes to town
        // after them. The notes are still those of the list it read.
        sim.deselect();
        assert!(sim.demolish_building(home_x, home_y));
        assert!(!sim.pick_letter(0) && sim.inspect().is_empty());
        assert_eq!(sim.letter_notes(), notes);
        assert!(sim.letters().is_empty() && sim.letter_notes().is_empty());
    }

    #[test]
    fn an_answered_letter_pays_the_crew_and_the_page_is_told_the_thanks() {
        let mut sim = with_a_letter();
        let letters = sim.letters();
        let (home_x, home_y) = (letters[0], letters[1]);
        let name = sim.letter_notes()[0].split(':').next().unwrap().to_string();
        let work = crate::model_name(letters[6] as usize).to_lowercase();
        // Freeze growth with the first deck so this short commute
        // stays a drive. Remove other homes and clear live traffic
        // so the writer's next two drives to work are clear.
        sim.town.init_level_one_deck();
        for building in sim.buildings().chunks(6) {
            let (at, model) = ((building[0], building[1]), building[3]);
            if model <= 2.0 && at != (home_x, home_y) {
                assert!(sim.demolish_building(at.0, at.1));
            }
        }
        sim.clear_traffic();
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
        let said = format!("{name}: thank you. My drive to the {work} took ");
        assert!(notes.len() == 1 && notes[0].starts_with(&said), "{notes:?}");
        assert!(notes[0].ends_with(" s now."), "{notes:?}");

        // It fades over a day and is then gone.
        sim.step();
        assert!(sim.thanks()[3] < 1.0);
        for _ in 0..STEPS_A_DAY {
            sim.step();
        }
        assert!(sim.thanks().is_empty() && sim.thanks_notes().is_empty());
    }
}
