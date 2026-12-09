//! The land in a save, whole: its lakes, rivers, mountains, fertile soil,
//! trees and unlocked map tiles.

use super::{Blob, River, Terrain, Tiles, Tree};
use crate::save::saved;

saved!(Blob {
    centre,
    radius,
    waves
});
saved!(River { line, width });
saved!(Tree { pos, size });
saved!(Tiles {
    enabled,
    origin,
    size,
    radius,
    unlocked,
    tokens
});
saved!(Terrain {
    lakes,
    rivers,
    mountains,
    fertile,
    trees,
    tiles
});
