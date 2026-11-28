use super::{MakePlacement, PlacementError, PlacementEvent, PlacementId, UpdatePlacement};
use chrono::{DateTime, Days, NaiveDate, Utc};
use uuid::Uuid;

/// The agency's usual guarantee: a free replacement if the hire leaves within it.
pub const DEFAULT_GUARANTEE_DAYS: u32 = 90;
const MAX_GUARANTEE_DAYS: u32 = 365;
const MAX_FEE_BASIS_POINTS: u32 = 10_000;

/// Where a placement stands: made on the offer's acceptance, then the hire
/// starts, or it falls through before or during the guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlacementStatus {
    #[default]
    Placed,
    Started,
    FellThrough,
}

impl PlacementStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Placed => "placed",
            Self::Started => "started",
            Self::FellThrough => "fell_through",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "placed" => Some(Self::Placed),
            "started" => Some(Self::Started),
            "fell_through" => Some(Self::FellThrough),
            _ => None,
        }
    }
}

/// What a placement was made from, fixed once made: the application placed,
/// and the salary and the client's fee rate as they were then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementTerms {
    pub application_id: Uuid,
    pub candidate_id: Uuid,
    pub job_id: Uuid,
    pub client_id: Uuid,
    pub salary: i64,
    pub fee_basis_points: u32,
    pub placed_on: NaiveDate,
}

/// What a recruiter keeps up to date after the placement is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementFollowUp {
    pub start_date: Option<NaiveDate>,
    pub guarantee_days: u32,
    pub status: PlacementStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    id: PlacementId,
    terms: PlacementTerms,
    follow_up: PlacementFollowUp,
    created_at: DateTime<Utc>,
}

impl Placement {
    pub fn make(
        id: PlacementId,
        cmd: MakePlacement,
        now: DateTime<Utc>,
    ) -> Result<(Self, PlacementEvent), PlacementError> {
        let terms = cmd.terms;
        if terms.salary <= 0 {
            return Err(PlacementError::SalaryNotPositive);
        }
        if terms.fee_basis_points > MAX_FEE_BASIS_POINTS {
            return Err(PlacementError::FeeOutOfRange {
                max: MAX_FEE_BASIS_POINTS,
            });
        }
        let placement = Self {
            id,
            terms,
            follow_up: PlacementFollowUp {
                start_date: None,
                guarantee_days: DEFAULT_GUARANTEE_DAYS,
                status: PlacementStatus::Placed,
            },
            created_at: now,
        };
        Ok((placement, PlacementEvent::Made))
    }

    /// `None` when it changes nothing. On error the placement is left unchanged.
    pub fn update(
        &mut self,
        cmd: UpdatePlacement,
    ) -> Result<Option<PlacementEvent>, PlacementError> {
        let follow_up = cmd.follow_up;
        if follow_up.guarantee_days > MAX_GUARANTEE_DAYS {
            return Err(PlacementError::GuaranteeTooLong {
                max: MAX_GUARANTEE_DAYS,
            });
        }
        if follow_up
            .start_date
            .is_some_and(|d| d < self.terms.placed_on)
        {
            return Err(PlacementError::StartBeforePlaced);
        }
        if follow_up.status == PlacementStatus::Started && follow_up.start_date.is_none() {
            return Err(PlacementError::StartedWithoutStartDate);
        }
        if follow_up == self.follow_up {
            return Ok(None);
        }
        self.follow_up = follow_up;
        Ok(Some(PlacementEvent::Updated))
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    pub fn restore(
        id: PlacementId,
        terms: PlacementTerms,
        follow_up: PlacementFollowUp,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            terms,
            follow_up,
            created_at,
        }
    }

    pub fn id(&self) -> PlacementId {
        self.id
    }

    pub fn terms(&self) -> &PlacementTerms {
        &self.terms
    }

    pub fn follow_up(&self) -> &PlacementFollowUp {
        &self.follow_up
    }

    pub fn status(&self) -> PlacementStatus {
        self.follow_up.status
    }

    /// The agency's fee: `salary × fee_basis_points / 10 000`, rounded down.
    pub fn fee(&self) -> i64 {
        fee(self.terms.salary, self.terms.fee_basis_points)
    }

    pub fn guarantee_ends_on(&self) -> Option<NaiveDate> {
        self.follow_up.start_date.and_then(|start| {
            start.checked_add_days(Days::new(u64::from(self.follow_up.guarantee_days)))
        })
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn fee(salary: i64, fee_basis_points: u32) -> i64 {
    salary.saturating_mul(i64::from(fee_basis_points)) / 10_000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(raw: &str) -> NaiveDate {
        raw.parse().unwrap()
    }

    fn terms(salary: i64, fee_basis_points: u32) -> PlacementTerms {
        PlacementTerms {
            application_id: Uuid::new_v4(),
            candidate_id: Uuid::new_v4(),
            job_id: Uuid::new_v4(),
            client_id: Uuid::new_v4(),
            salary,
            fee_basis_points,
            placed_on: date("2026-03-01"),
        }
    }

    fn made() -> Placement {
        Placement::make(
            PlacementId::new(),
            MakePlacement {
                terms: terms(80_000, 2000),
            },
            Utc::now(),
        )
        .unwrap()
        .0
    }

    fn follow_up(start: Option<&str>, days: u32, status: PlacementStatus) -> UpdatePlacement {
        UpdatePlacement {
            placement_id: PlacementId::new(),
            follow_up: PlacementFollowUp {
                start_date: start.map(date),
                guarantee_days: days,
                status,
            },
        }
    }

    #[test]
    fn a_placement_earns_its_fee_rate_of_the_salary() {
        let placement = made();
        assert_eq!(placement.fee(), 16_000);
        assert_eq!(placement.status(), PlacementStatus::Placed);
        assert_eq!(placement.follow_up().guarantee_days, DEFAULT_GUARANTEE_DAYS);
        assert_eq!(fee(33_333, 1500), 4999);
    }

    #[test]
    fn a_placement_needs_a_salary_and_a_fee_rate_in_range() {
        let make = |salary, bps| {
            Placement::make(
                PlacementId::new(),
                MakePlacement {
                    terms: terms(salary, bps),
                },
                Utc::now(),
            )
            .map(|(p, _)| p)
        };
        assert_eq!(make(0, 2000), Err(PlacementError::SalaryNotPositive));
        assert_eq!(
            make(1, 10_001),
            Err(PlacementError::FeeOutOfRange { max: 10_000 })
        );
    }

    #[test]
    fn the_guarantee_runs_from_the_start_date() {
        let mut placement = made();
        assert_eq!(placement.guarantee_ends_on(), None);
        let event = placement.update(follow_up(Some("2026-04-01"), 30, PlacementStatus::Started));
        assert_eq!(event, Ok(Some(PlacementEvent::Updated)));
        assert_eq!(placement.guarantee_ends_on(), Some(date("2026-05-01")));
    }

    #[test]
    fn an_update_changing_nothing_says_nothing_happened() {
        let mut placement = made();
        let same = follow_up(None, DEFAULT_GUARANTEE_DAYS, PlacementStatus::Placed);
        assert_eq!(placement.update(same), Ok(None));
    }

    #[test]
    fn a_rejected_update_leaves_the_placement_unchanged() {
        let mut placement = made();
        let before = placement.clone();
        assert_eq!(
            placement.update(follow_up(None, 30, PlacementStatus::Started)),
            Err(PlacementError::StartedWithoutStartDate)
        );
        assert_eq!(
            placement.update(follow_up(Some("2026-02-01"), 30, PlacementStatus::Placed)),
            Err(PlacementError::StartBeforePlaced)
        );
        assert_eq!(
            placement.update(follow_up(None, 366, PlacementStatus::Placed)),
            Err(PlacementError::GuaranteeTooLong { max: 365 })
        );
        assert_eq!(placement, before);
    }
}
