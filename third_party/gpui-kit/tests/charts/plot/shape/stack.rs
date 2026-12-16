#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug)]
    struct SalesData {
        #[allow(dead_code)]
        date: String,
        apples: f32,
        bananas: f32,
        cherries: f32,
    }

    #[test]
    fn test_basic_stack() {
        let data = vec![
            SalesData {
                date: "Jan".to_string(),
                apples: 10.0,
                bananas: 20.0,
                cherries: 30.0,
            },
            SalesData {
                date: "Feb".to_string(),
                apples: 15.0,
                bananas: 25.0,
                cherries: 35.0,
            },
        ];

        let stack = Stack::new()
            .data(data)
            .keys(vec!["apples", "bananas", "cherries"])
            .value(|d, key| match key {
                "apples" => Some(d.apples),
                "bananas" => Some(d.bananas),
                "cherries" => Some(d.cherries),
                _ => None,
            });

        let series = stack.series();

        assert_eq!(series.len(), 3);
        assert_eq!(series[0].key, "apples");
        assert_eq!(series[0].points[0].y0, 0.0);
        assert_eq!(series[0].points[0].y1, 10.0);

        assert_eq!(series[1].key, "bananas");
        assert_eq!(series[1].points[0].y0, 10.0);
        assert_eq!(series[1].points[0].y1, 30.0);

        assert_eq!(series[2].key, "cherries");
        assert_eq!(series[2].points[0].y0, 30.0);
        assert_eq!(series[2].points[0].y1, 60.0);
    }
}
