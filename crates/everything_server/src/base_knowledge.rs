use everything::{
    base::{BASE, BASE_WITH_NAMES},
    knowledge::Knowledge,
};

/// One of the base knowledge sets shipped with the Everything backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseKnowledge {
    /// The base knowledge that is required for a valid knowledge base.
    Base,
    /// The base knowledge with names, a superset of [`Self::Base`].
    WithNames,
}

impl BaseKnowledge {
    /// Returns the knowledge of this base.
    #[must_use]
    pub fn knowledge(self) -> &'static Knowledge {
        match self {
            Self::Base => &BASE,
            Self::WithNames => &BASE_WITH_NAMES,
        }
    }
}
