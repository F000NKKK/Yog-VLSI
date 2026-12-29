//! Physical storage for a child's remembered input sample.
//! Validity is independent of the allocation: an empty valid sample is
//! distinct from an unknown sample, and invalidation can retain capacity.

#[derive(Clone, Default)]
pub(super) struct SettledSample {
    values: Vec<u8>,
    valid: bool,
}

impl SettledSample {
    pub(super) fn sample(&self) -> Option<&[u8]> {
        self.valid.then_some(self.values.as_slice())
    }

    pub(super) fn remember(&mut self, values: &[u8]) {
        self.values.clear();
        self.values.extend_from_slice(values);
        self.valid = true;
    }

    pub(super) fn invalidate(&mut self) {
        self.values.clear();
        self.valid = false;
    }

    /// The historical oracle deliberately owns a fresh optional sample.
    #[cfg(test)]
    pub(super) fn from_legacy(sample: Option<Vec<u8>>) -> Self {
        match sample {
            Some(values) => Self {
                values,
                valid: true,
            },
            None => Self::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn capacity(&self) -> usize {
        self.values.capacity()
    }
}
