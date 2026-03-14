use std::sync::atomic::{AtomicU64, Ordering};

/// Thread-safe unique key generator with a fixed prefix.
///
/// Produces keys like `"RTMPPUBSUB1"`, `"RTMPPUBSUB2"`, etc.
pub struct UniqueKeyGenerator {
    prefix: &'static str,
    counter: AtomicU64,
}

impl UniqueKeyGenerator {
    pub const fn new(prefix: &'static str) -> Self {
        Self {
            prefix,
            counter: AtomicU64::new(0),
        }
    }

    pub fn gen(&self) -> String {
        let n = self.counter.fetch_add(1, Ordering::Relaxed) + 1;
        format!("{}{}", self.prefix, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_sequential_keys() {
        let gen = UniqueKeyGenerator::new("TEST");
        assert_eq!(gen.gen(), "TEST1");
        assert_eq!(gen.gen(), "TEST2");
        assert_eq!(gen.gen(), "TEST3");
    }
}
