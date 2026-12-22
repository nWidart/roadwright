//! UniFFI hands Kotlin each number of a `Vec<f32>` as an object of its
//! own. The large float lists that change on every step cross the bridge
//! as bytes instead, and each language reads them back as one flat array:
//! a `FloatArray` in Kotlin and `[Float]` in Swift. See `uniffi.toml`.
use std::ops::Deref;

/// Floats sent as little-endian bytes, four for each float.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackedFloats(pub Vec<f32>);

uniffi::custom_type!(
    /// Floats that cross the bridge as little-endian bytes. Kotlin reads them
    /// as a FloatArray and Swift as [Float].
    PackedFloats, Vec<u8>, {
    lower: |floats| floats.0.iter().flat_map(|f| f.to_le_bytes()).collect(),
    try_lift: |bytes| {
        let (floats, rest) = bytes.as_chunks::<4>();
        if !rest.is_empty() {
            uniffi::deps::anyhow::bail!("{} bytes do not make whole floats", bytes.len());
        }
        Ok(PackedFloats(floats.iter().map(|b| f32::from_le_bytes(*b)).collect()))
    },
});

impl From<Vec<f32>> for PackedFloats {
    fn from(floats: Vec<f32>) -> Self {
        Self(floats)
    }
}

impl Deref for PackedFloats {
    type Target = Vec<f32>;

    fn deref(&self) -> &Vec<f32> {
        &self.0
    }
}

/// One line or outline of a list that gives, for each, the number of its
/// points, `extra` more values, then the points.
pub(crate) struct Line<'a> {
    pub extra: &'a [f32],
    pub points: &'a [[f32; 2]],
}

/// The lines of such a list, up to one that is cut short.
pub(crate) fn lines(mut list: &[f32], extra: usize) -> impl Iterator<Item = Line<'_>> {
    std::iter::from_fn(move || {
        let (&count, rest) = list.split_first()?;
        let (extra, rest) = rest.split_at_checked(extra)?;
        let (points, rest) = rest.split_at_checked(2 * count as usize)?;
        list = rest;
        Some(Line {
            extra,
            points: points.as_chunks::<2>().0,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::PackedFloats;
    use crate::UniFfiTag;
    use uniffi::{Lift, Lower};

    #[test]
    fn floats_cross_as_a_length_then_little_endian_bytes() {
        let mut buf = Vec::new();
        <PackedFloats as Lower<UniFfiTag>>::write(PackedFloats(vec![1., -2.5]), &mut buf);
        // The length is a big-endian i32, as for any bytes UniFFI sends.
        assert_eq!(
            buf,
            [0, 0, 0, 8, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x20, 0xc0]
        );
        let read = <PackedFloats as Lift<UniFfiTag>>::try_read(&mut &buf[..]).unwrap();
        assert_eq!(read, PackedFloats(vec![1., -2.5]));
    }

    #[test]
    fn bytes_that_do_not_make_whole_floats_are_refused() {
        let buf = [0, 0, 0, 3, 1, 2, 3];
        assert!(<PackedFloats as Lift<UniFfiTag>>::try_read(&mut &buf[..]).is_err());
    }
}
