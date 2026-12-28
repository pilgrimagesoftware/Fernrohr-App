//! The log lines a test's code writes, for a test about what is or isn't
//! logged.

/// Every log line written in this test binary, as "target message", captured
/// once the first test asks for it. Lines from other tests mix in, so look for
/// something only the asking test can have logged.
pub(crate) fn captured_logs() -> &'static parking_lot::Mutex<Vec<String>> {
    struct Capture;
    static LINES: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());
    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            LINES
                .lock()
                .push(format!("{} {}", record.target(), record.args()));
        }
        fn flush(&self) {}
    }
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        if log::set_logger(&Capture).is_ok() {
            log::set_max_level(log::LevelFilter::Trace);
        }
    });
    &LINES
}
