use super::{JobDetails, JobError, JobEvent, JobId, JobStatus, OpenJob, UpdateJob, Workplace};
use chrono::{DateTime, Utc};
use uuid::Uuid;

const MAX_TITLE_LEN: usize = 200;
const MAX_SKILLS: usize = 50;
const MAX_SKILL_LEN: usize = 50;
const MAX_LOCATION_LEN: usize = 200;
const MAX_DESCRIPTION_LEN: usize = 10_000;
/// A yearly figure in whole currency units; anything above is a typo.
const MAX_SALARY: i64 = 100_000_000;

/// A requisition: a role a client is hiring for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    id: JobId,
    details: JobDetails,
    created_at: DateTime<Utc>,
}

impl Job {
    pub fn open(id: JobId, cmd: OpenJob, now: DateTime<Utc>) -> Result<(Self, JobEvent), JobError> {
        let job = Self {
            id,
            details: validate(cmd.details)?,
            created_at: now,
        };
        Ok((job, JobEvent::Opened))
    }

    /// Replaces every detail, the status included. On error the job is left unchanged.
    pub fn update(&mut self, cmd: UpdateJob) -> Result<JobEvent, JobError> {
        self.details = validate(cmd.details)?;
        Ok(JobEvent::Updated)
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    pub fn restore(id: JobId, details: JobDetails, created_at: DateTime<Utc>) -> Self {
        Self {
            id,
            details,
            created_at,
        }
    }

    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn client_id(&self) -> Uuid {
        self.details.client_id
    }

    pub fn title(&self) -> &str {
        &self.details.title
    }

    pub fn description(&self) -> &str {
        &self.details.description
    }

    pub fn required_skills(&self) -> &[String] {
        &self.details.required_skills
    }

    pub fn salary_min(&self) -> Option<i64> {
        self.details.salary_min
    }

    pub fn salary_max(&self) -> Option<i64> {
        self.details.salary_max
    }

    pub fn location(&self) -> &str {
        &self.details.location
    }

    pub fn workplace(&self) -> Workplace {
        self.details.workplace
    }

    pub fn status(&self) -> JobStatus {
        self.details.status
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn validate(d: JobDetails) -> Result<JobDetails, JobError> {
    let title = d.title.trim();
    if title.is_empty() {
        return Err(JobError::EmptyTitle);
    }
    if title.chars().count() > MAX_TITLE_LEN {
        return Err(JobError::TitleTooLong { max: MAX_TITLE_LEN });
    }
    if d.client_id.is_nil() {
        return Err(JobError::NoClient);
    }
    for salary in [d.salary_min, d.salary_max].into_iter().flatten() {
        if !(0..=MAX_SALARY).contains(&salary) {
            return Err(JobError::InvalidSalary { max: MAX_SALARY });
        }
    }
    if let (Some(min), Some(max)) = (d.salary_min, d.salary_max)
        && min > max
    {
        return Err(JobError::InvertedSalaryBand);
    }
    let location = bounded(&d.location, "location", MAX_LOCATION_LEN)?;
    let description = bounded(&d.description, "description", MAX_DESCRIPTION_LEN)?;
    Ok(JobDetails {
        title: title.to_string(),
        required_skills: skills(&d.required_skills)?,
        location,
        description,
        ..d
    })
}

fn bounded(raw: &str, field: &'static str, max: usize) -> Result<String, JobError> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(JobError::FieldTooLong { field, max });
    }
    Ok(value.to_string())
}

/// Trimmed, blanks dropped, duplicates (ignoring case) dropped keeping the first spelling.
fn skills(raw: &[String]) -> Result<Vec<String>, JobError> {
    let invalid = JobError::InvalidSkills {
        max: MAX_SKILLS,
        max_len: MAX_SKILL_LEN,
    };
    let mut out: Vec<String> = Vec::new();
    for skill in raw.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if skill.chars().count() > MAX_SKILL_LEN {
            return Err(invalid);
        }
        if !out.iter().any(|s| s.eq_ignore_ascii_case(skill)) {
            out.push(skill.to_string());
        }
    }
    if out.len() > MAX_SKILLS {
        return Err(invalid);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details() -> JobDetails {
        JobDetails {
            client_id: Uuid::from_u128(1),
            title: "  Senior Rust Engineer ".into(),
            required_skills: vec!["Rust".into(), " rust ".into(), "".into(), "SQL".into()],
            salary_min: Some(80_000),
            salary_max: Some(100_000),
            ..Default::default()
        }
    }

    fn open(d: JobDetails) -> Result<Job, JobError> {
        Job::open(JobId::new(), OpenJob { details: d }, Utc::now()).map(|(job, _)| job)
    }

    #[test]
    fn opening_trims_the_title_and_dedupes_skills() {
        let job = open(details()).unwrap();
        assert_eq!(job.title(), "Senior Rust Engineer");
        assert_eq!(job.required_skills(), ["Rust", "SQL"]);
        assert_eq!(job.status(), JobStatus::Open);
    }

    #[test]
    fn a_job_needs_a_title_a_client_and_a_sane_band() {
        let blank = JobDetails {
            title: " ".into(),
            ..details()
        };
        assert_eq!(open(blank), Err(JobError::EmptyTitle));
        let orphan = JobDetails {
            client_id: Uuid::nil(),
            ..details()
        };
        assert_eq!(open(orphan), Err(JobError::NoClient));
        let inverted = JobDetails {
            salary_min: Some(2),
            salary_max: Some(1),
            ..details()
        };
        assert_eq!(open(inverted), Err(JobError::InvertedSalaryBand));
        let negative = JobDetails {
            salary_min: Some(-1),
            ..details()
        };
        assert_eq!(
            open(negative),
            Err(JobError::InvalidSalary { max: MAX_SALARY })
        );
    }

    #[test]
    fn a_rejected_update_leaves_the_job_unchanged() {
        let mut job = open(details()).unwrap();
        let before = job.clone();
        let result = job.update(UpdateJob {
            job_id: job.id(),
            details: JobDetails {
                title: "".into(),
                ..details()
            },
        });
        assert_eq!(result, Err(JobError::EmptyTitle));
        assert_eq!(job, before);
    }
}
