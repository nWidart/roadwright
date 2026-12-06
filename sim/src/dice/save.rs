//! The dice in a save.

use super::Rng;
use crate::save::{LoadError, Reader, Saved};

impl Saved for Rng {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }

    /// Dice at 0 would stay there, and give 0 for ever.
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        match u64::read(from)? {
            0 => Err(LoadError::Damaged),
            state => Ok(Rng(state)),
        }
    }
}
