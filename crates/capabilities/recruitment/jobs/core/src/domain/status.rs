/// Where a requisition stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JobStatus {
    #[default]
    Open,
    OnHold,
    Filled,
    Closed,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::OnHold => "on_hold",
            Self::Filled => "filled",
            Self::Closed => "closed",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "open" => Some(Self::Open),
            "on_hold" => Some(Self::OnHold),
            "filled" => Some(Self::Filled),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Where the hire would work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Workplace {
    #[default]
    Onsite,
    Hybrid,
    Remote,
}

impl Workplace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Onsite => "onsite",
            Self::Hybrid => "hybrid",
            Self::Remote => "remote",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "onsite" => Some(Self::Onsite),
            "hybrid" => Some(Self::Hybrid),
            "remote" => Some(Self::Remote),
            _ => None,
        }
    }
}
