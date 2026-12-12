use std::sync::Arc;

/// A no-op by default. Construct lines lazily, exclusively from constants and
/// parsed fields. Never accept URLs, headers, response bodies or I/O errors here.
#[derive(Clone, Default)]
pub(crate) struct Trace(Option<Arc<dyn Fn(String) + Send + Sync>>);

impl Trace {
    pub fn enabled(&self) -> bool {
        self.0.is_some()
    }

    pub fn new(sink: impl Fn(String) + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(sink)))
    }

    pub fn emit(&self, line: impl FnOnce() -> String) {
        if let Some(sink) = &self.0 {
            sink(line());
        }
    }
}
