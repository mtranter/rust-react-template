/// How experienced a candidate is, coarsely, as agencies band roles.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr, strum::EnumString,
)]
#[strum(serialize_all = "camelCase")]
pub enum Seniority {
    Junior,
    Mid,
    Senior,
    Lead,
    Principal,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr, strum::EnumString,
)]
#[strum(serialize_all = "camelCase")]
pub enum RemotePreference {
    Onsite,
    Hybrid,
    Remote,
}

/// Where a candidate stands in the talent pool, not in any one job's pipeline.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr, strum::EnumString,
)]
#[strum(serialize_all = "camelCase")]
pub enum CandidateStatus {
    /// Looking now.
    Active,
    /// Open to the right role.
    Passive,
    Placed,
    Archived,
}

impl Seniority {
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

impl RemotePreference {
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

impl CandidateStatus {
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}
