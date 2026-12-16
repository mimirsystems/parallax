#[cfg(test)]
mod tests {
    use super::*;

    struct Nop;
    impl EditorSink for Nop {
        fn report(&self, _: u64, _: &TextLayout) {}
        fn begin_pieces(&self, _: u64) {}
        fn report_text_piece(&self, _: u64, _: usize, _: &TextLayout) {}
        fn report_box_piece(&self, _: u64, _: Range<usize>, _: Bounds<Pixels>) {}
        fn report_empty_piece(&self, _: u64, _: usize, _: Bounds<Pixels>) {}
        fn backgrounds(&self, _: u64) -> Vec<(Range<usize>, Hsla)> {
            Vec::new()
        }
    }

    #[test]
    fn with_sink_restores_on_panic() {
        let result = std::panic::catch_unwind(|| {
            with_sink(Rc::new(Nop), || {
                assert!(current().is_some());
                panic!("boom");
            })
        });
        assert!(result.is_err());
        assert!(current().is_none(), "sink is cleared after a panic");
    }
}
