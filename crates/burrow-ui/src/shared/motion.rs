//! The easing of the web draft's transitions.

/// CSS `ease`, that is cubic-bezier(0.25, 0.1, 0.25, 1): GPUI has no such curve, and the draft's notice moves along it.
pub(crate) fn ease(t: f32) -> f32 {
    const X1: f32 = 0.25;
    const Y1: f32 = 0.1;
    const X2: f32 = 0.25;
    const Y2: f32 = 1.;

    // One coordinate of the curve at parameter `s`, whose end points are 0 and 1.
    fn bezier(s: f32, p1: f32, p2: f32) -> f32 {
        let u = 1. - s;
        3. * u * u * s * p1 + 3. * u * s * s * p2 + s * s * s
    }

    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    // x grows with the parameter, so halving the range finds the parameter whose x is `t`; y there is the answer.
    let (mut low, mut high) = (0_f32, 1_f32);
    for _ in 0..24 {
        let middle = low.midpoint(high);
        if bezier(middle, X1, X2) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    bezier(low.midpoint(high), Y1, Y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_starts_at_zero_and_ends_at_one() {
        assert_eq!(ease(0.), 0.);
        assert_eq!(ease(1.), 1.);
    }

    #[test]
    fn ease_is_the_css_curve_at_its_middle() {
        assert!((ease(0.5) - 0.8024).abs() < 0.001);
    }
}
