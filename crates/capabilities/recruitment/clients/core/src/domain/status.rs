/// Where the agency stands with a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientStatus {
    #[default]
    Prospect,
    Active,
    Dormant,
}

impl ClientStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prospect => "prospect",
            Self::Active => "active",
            Self::Dormant => "dormant",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "prospect" => Some(Self::Prospect),
            "active" => Some(Self::Active),
            "dormant" => Some(Self::Dormant),
            _ => None,
        }
    }
}
