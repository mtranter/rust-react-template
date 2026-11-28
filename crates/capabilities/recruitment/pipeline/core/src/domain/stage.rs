/// Where an application stands, in the order a placement passes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray)]
pub enum Stage {
    #[default]
    Sourced,
    Screened,
    Submitted,
    Interviewing,
    Offer,
    Placed,
    Rejected,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sourced => "sourced",
            Self::Screened => "screened",
            Self::Submitted => "submitted",
            Self::Interviewing => "interviewing",
            Self::Offer => "offer",
            Self::Placed => "placed",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        <Self as strum::VariantArray>::VARIANTS
            .iter()
            .copied()
            .find(|s| s.as_str() == raw)
    }

    /// An offer names its salary, and a placement keeps it.
    pub fn needs_salary(self) -> bool {
        matches!(self, Self::Offer | Self::Placed)
    }
}
