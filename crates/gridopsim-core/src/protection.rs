//! Overload protection: a thermal image of each line's conductor, as a relay keeps it (IEC 60255-149).
//!
//! Heat is the conductor's temperature rise as a share of the permissible one. It follows the square of
//! the loading with the line's time constant, and the line trips at 1. So a line may be overloaded for a
//! while: the shorter, the higher the overload, and the more it carried before.

/// The heat after some time at a loading.
pub fn heat_after(heat: f64, loading: f64, minutes: f64, time_constant: f64) -> f64 {
    let settles_at = loading * loading;
    settles_at + (heat - settles_at) * (-minutes / time_constant).exp()
}

/// Minutes until a line trips if its loading stays. `None` if it may stay for good.
pub fn minutes_left(heat: f64, loading: f64, time_constant: f64) -> Option<f64> {
    let settles_at = loading * loading;
    if loading <= 1.0 {
        None
    } else if heat >= 1.0 {
        Some(0.0)
    } else {
        Some(time_constant * ((settles_at - heat) / (settles_at - 1.0)).ln())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_trips_when_its_heat_gets_to_one() {
        for (heat, loading) in [(0.0, 1.05), (0.5, 1.3), (0.9, 2.0)] {
            let left = minutes_left(heat, loading, 15.0).unwrap();
            assert!((heat_after(heat, loading, left, 15.0) - 1.0).abs() < 1e-9);
        }
        assert_eq!(minutes_left(0.9, 1.0, 15.0), None);
        assert_eq!(minutes_left(1.1, 1.2, 15.0), Some(0.0));
    }

    /// By hand, with 15 minutes: from 80 % to 120 %, 15·ln(0.80 / 0.44).
    #[test]
    fn more_load_before_or_now_leaves_less_time() {
        let left = |before: f64, now| minutes_left(before * before, now, 15.0).unwrap();
        assert!((left(0.8, 1.2) - 8.97).abs() < 0.01);
        assert!(left(0.5, 1.2) > left(0.8, 1.2));
        assert!(left(0.8, 1.5) < left(0.8, 1.2));
    }

    #[test]
    fn two_short_times_are_one_long_one() {
        let twice = heat_after(heat_after(0.3, 1.1, 4.0, 15.0), 1.1, 6.0, 15.0);
        assert!((twice - heat_after(0.3, 1.1, 10.0, 15.0)).abs() < 1e-12);
    }
}
