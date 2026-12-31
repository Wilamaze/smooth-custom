//! The mark of the program: a gumdrop, colored in.

/// Its outline in a square from 0 to 1, clockwise from the lower left.
pub fn gumdrop() -> Vec<(f32, f32)> {
    type P = (f32, f32);
    // The right half from the middle of the foot to the top; the left one is the same, mirrored.
    const HALF: [[P; 4]; 4] = [
        [(0.500, 0.920), (0.620, 0.920), (0.700, 0.920), (0.770, 0.920)],
        [(0.770, 0.920), (0.920, 0.920), (0.980, 0.830), (0.965, 0.710)],
        [(0.965, 0.710), (0.940, 0.500), (0.900, 0.360), (0.810, 0.240)],
        [(0.810, 0.240), (0.730, 0.130), (0.620, 0.080), (0.500, 0.080)],
    ];
    let at = |[a, b, c, d]: [P; 4], t: f32| {
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
    };
    let right: Vec<P> = HALF.iter().flat_map(|b| (0..16).map(|i| at(*b, i as f32 / 16.0))).chain([(0.50, 0.08)]).collect();
    let left = right.iter().rev().skip(1).map(|p| (1.0 - p.0, p.1));
    right.iter().copied().chain(left).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_closed_and_even() {
        let v = gumdrop();
        assert_eq!(v.first(), v.last());
        assert!(v.iter().all(|p| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1)));
        let (l, r) = v.iter().fold((1.0f32, 0.0f32), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        assert!((l + r - 1.0).abs() < 1e-4 && r - l > 0.85);
    }
}
