//! The land in a save, whole: its lakes, rivers, mountains and trees.

use super::{Blob, River, Terrain, Tree};
use crate::save::saved;

saved!(Blob {
    centre,
    radius,
    waves
});
saved!(River { line, width });
saved!(Tree { pos, size });
saved!(Terrain {
    lakes,
    rivers,
    mountains,
    trees
});
