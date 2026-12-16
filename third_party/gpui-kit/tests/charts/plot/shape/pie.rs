#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pie() {
        let pie = Pie::new().value(|v| Some(*v));

        let data = vec![1., 1., 1.];
        let arcs = pie.arcs(&data);

        assert_eq!(arcs.len(), 3);

        assert_eq!(arcs[0].value, 1.);
        assert_eq!(arcs[1].value, 1.);
        assert_eq!(arcs[2].value, 1.);

        assert_eq!(arcs[0].start_angle, 0.);
        assert_eq!(arcs[0].end_angle, arcs[1].start_angle);
        assert_eq!(arcs[1].end_angle, arcs[2].start_angle);
        assert_eq!(arcs[2].end_angle, TAU);
    }

    #[test]
    fn test_pie_zero_values() {
        let pie = Pie::new().value(|v| Some(*v));
        let data = vec![0., 1., 0., 2.];
        let arcs = pie.arcs(&data);

        assert_eq!(arcs.len(), 2);
        assert_eq!(arcs[0].value, 1.);
        assert_eq!(arcs[1].value, 2.);
        assert_eq!(arcs[0].index, 1);
        assert_eq!(arcs[1].index, 3);
    }
}
