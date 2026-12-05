/// The share of the body the results take, as `split.ts` sets it.
pub const DEFAULT_SPLIT: f32 = 0.35;
pub const MIN_SPLIT: f32 = 0.25;
pub const MAX_SPLIT: f32 = 0.75;
pub const SPLIT_KEY_STEP: f32 = 0.02;

pub fn clamp_split(ratio: f32) -> f32 {
    ratio.clamp(MIN_SPLIT, MAX_SPLIT)
}

pub fn split_at(pointer_x: f32, left: f32, width: f32) -> f32 {
    if width <= 0. {
        return DEFAULT_SPLIT;
    }

    clamp_split((pointer_x - left) / width)
}

pub fn stored_split(saved: Option<f32>) -> f32 {
    saved
        .filter(|ratio| ratio.is_finite())
        .map_or(DEFAULT_SPLIT, clamp_split)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_pointer_within_the_limits() {
        assert_eq!(split_at(600., 100., 1000.), 0.5);
        assert_eq!(split_at(110., 100., 1000.), MIN_SPLIT);
        assert_eq!(split_at(1090., 100., 1000.), MAX_SPLIT);
        assert_eq!(split_at(500., 100., 0.), DEFAULT_SPLIT);
    }

    #[test]
    fn reads_a_saved_ratio_or_falls_back_to_the_default() {
        assert_eq!(stored_split(None), DEFAULT_SPLIT);
        assert_eq!(stored_split(Some(f32::NAN)), DEFAULT_SPLIT);
        assert_eq!(stored_split(Some(0.9)), MAX_SPLIT);
        assert_eq!(stored_split(Some(0.4)), 0.4);
    }
}
