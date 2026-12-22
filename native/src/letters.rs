//! Read mail with the existing status update. Only the town settles a letter.
use sim::{
    budget::FOR_A_LETTER,
    town::{ANSWERED_AT, QUICK_DRIVES},
};
use sim_wasm::Sim;

use crate::words::dollars;

#[derive(uniffi::Record)]
pub struct ResidentMail {
    pub open: Vec<ResidentLetter>,
    pub thanks: Vec<LetterThanks>,
}

#[derive(uniffi::Record)]
pub struct ResidentLetter {
    pub writer: String,
    pub said: String,
    pub help: String,
    pub x: f32,
    pub y: f32,
    pub home_x: f32,
    pub home_y: f32,
    pub at_drive: bool,
    pub has_stretch: bool,
    pub latest: f32,
    pub quick: u32,
    pub needed: u32,
    pub quick_limit: f32,
    pub reward: u32,
    /// The words of the letter alone, in quotes.
    #[uniffi(default = "")]
    pub quote: String,
    /// What the pin marks. Empty for a letter with live advice in `help`.
    #[uniffi(default = "")]
    pub pin_note: String,
    /// How many good trips answer the letter, by the rules of this town. It
    /// replaces the sentence that the phones make of `quick` and `needed`.
    /// Empty for a letter with live advice.
    #[uniffi(default = "")]
    pub progress: String,
}

fn quote(said: &str) -> String {
    let words = said.split_once(": ").map_or(said, |(_, words)| words);
    let mut letters = words.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("“{first}{}”", letters.as_str())
}

fn progress(quick: u32, generated: bool, free: bool) -> String {
    let pays = if free {
        String::new()
    } else {
        format!(" and pay {}", dollars(FOR_A_LETTER.into()))
    };
    let answer = format!("{QUICK_DRIVES} in a row answer the letter{pays}.");
    if generated {
        format!(
            "{quick} of {QUICK_DRIVES} reliable trips to work. Drive, walk or ride. Leave by shift start and arrive on time within twice the reference time. Missed service breaks the run. {answer}"
        )
    } else {
        format!("{quick} of {QUICK_DRIVES} quick drives to work. {answer}")
    }
}

#[derive(uniffi::Record)]
pub struct LetterThanks {
    pub at: u64,
    pub said: String,
    pub home_x: f32,
    pub home_y: f32,
    pub paid: u32,
    pub left: f32,
}

pub(super) struct Survey {
    tick: u64,
    counts: (usize, usize),
}

impl Survey {
    pub fn before(sim: &Sim) -> Self {
        Self {
            tick: sim.tick(),
            counts: sim.letter_counts(),
        }
    }

    // Always refresh on load and edits (zero steps), arrival, removal and
    // expiry. Recheck live advice and changing routes once per simulated second.
    pub fn after(self, sim: &Sim) -> Option<ResidentMail> {
        let counts = sim.letter_counts();
        if self.tick != sim.tick()
            && self.counts == counts
            && (counts == (0, 0) || self.tick / 10 == sim.tick() / 10)
        {
            return None;
        }
        let mut open = Vec::new();
        if counts.0 > 0 {
            for (letter, help) in sim.open_letters() {
                let pin = letter.pin();
                let commute = help.is_empty();
                open.push(ResidentLetter {
                    quote: quote(&letter.said()),
                    pin_note: match (commute, letter.at_the_drive) {
                        (false, _) => "",
                        (true, true) => "The pin is where they wait to pull out of their drive.",
                        (true, false) => "The pin is where they lose the most time.",
                    }
                    .into(),
                    progress: if commute {
                        progress(letter.quick, sim.generated_play(), sim.free_build())
                    } else {
                        String::new()
                    },
                    writer: letter.writer.to_bits().get().to_string(),
                    said: letter.said(),
                    help,
                    x: pin.x,
                    y: pin.y,
                    home_x: letter.home.x,
                    home_y: letter.home.y,
                    at_drive: letter.at_the_drive,
                    has_stretch: letter.stretch.is_some(),
                    latest: letter.latest,
                    quick: letter.quick,
                    needed: if commute { QUICK_DRIVES } else { 0 },
                    quick_limit: ANSWERED_AT,
                    reward: if commute && !sim.free_build() {
                        FOR_A_LETTER
                    } else {
                        0
                    },
                });
            }
        }
        let thanks = sim
            .active_thanks()
            .into_iter()
            .map(|t| LetterThanks {
                at: t.at,
                said: t.said(),
                home_x: t.home.x,
                home_y: t.home.y,
                paid: t.paid,
                left: t.left(sim.tick()),
            })
            .collect();
        Some(ResidentMail { open, thanks })
    }
}

#[cfg(test)]
mod tests;
