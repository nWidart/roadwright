//! The lights and signs in a save, as they are kept: fitting their
//! junction or not.

use super::{ByHand, Controls, Lights, PhaseKey, Sign};
use crate::junction::Movement;
use crate::save::{saved, saved_as_choice};

saved_as_choice!(Sign: [Sign::Yield, Sign::Stop]);
saved!(Movement { entry, exit });
saved!(PhaseKey { road, left_turns });
saved!(ByHand { phases, movements });
saved!(Lights {
    since,
    greens,
    by_hand
});
saved!(Controls { signs, lights });
