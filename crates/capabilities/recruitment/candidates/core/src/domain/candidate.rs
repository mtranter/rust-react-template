use super::{
    CandidateError, CandidateEvent, CandidateId, CandidateProfile, CandidateStatus,
    RegisterCandidate, RemotePreference, Seniority, UpdateCandidate,
};
use chrono::{DateTime, Utc};

const MAX_NAME_LEN: usize = 200;
const MAX_EMAIL_LEN: usize = 320;
const MAX_SKILLS: usize = 50;
const MAX_SKILL_LEN: usize = 50;
const MAX_LOCATION_LEN: usize = 200;
const MAX_NOTES_LEN: usize = 10_000;
/// A yearly figure in whole currency units; anything above is a typo.
const MAX_SALARY: i64 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    id: CandidateId,
    name: String,
    email: Option<String>,
    skills: Vec<String>,
    seniority: Seniority,
    location: String,
    remote_preference: RemotePreference,
    salary_expectation: Option<i64>,
    status: CandidateStatus,
    notes: String,
    created_at: DateTime<Utc>,
}

/// A profile that holds the aggregate's invariants.
struct Valid(CandidateProfile);

impl Candidate {
    pub fn register(
        id: CandidateId,
        cmd: RegisterCandidate,
        now: DateTime<Utc>,
    ) -> Result<(Self, CandidateEvent), CandidateError> {
        let Valid(p) = validate(cmd.profile)?;
        let candidate = Self {
            id,
            name: p.name,
            email: p.email,
            skills: p.skills,
            seniority: p.seniority,
            location: p.location,
            remote_preference: p.remote_preference,
            salary_expectation: p.salary_expectation,
            status: p.status,
            notes: p.notes,
            created_at: now,
        };
        Ok((candidate, CandidateEvent::Registered))
    }

    /// On error the candidate is left unchanged.
    pub fn update(&mut self, cmd: UpdateCandidate) -> Result<CandidateEvent, CandidateError> {
        let Valid(p) = validate(cmd.profile)?;
        self.name = p.name;
        self.email = p.email;
        self.skills = p.skills;
        self.seniority = p.seniority;
        self.location = p.location;
        self.remote_preference = p.remote_preference;
        self.salary_expectation = p.salary_expectation;
        self.status = p.status;
        self.notes = p.notes;
        Ok(CandidateEvent::Updated)
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    pub fn restore(id: CandidateId, profile: CandidateProfile, created_at: DateTime<Utc>) -> Self {
        let p = profile;
        Self {
            id,
            name: p.name,
            email: p.email,
            skills: p.skills,
            seniority: p.seniority,
            location: p.location,
            remote_preference: p.remote_preference,
            salary_expectation: p.salary_expectation,
            status: p.status,
            notes: p.notes,
            created_at,
        }
    }

    pub fn id(&self) -> CandidateId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn skills(&self) -> &[String] {
        &self.skills
    }

    pub fn seniority(&self) -> Seniority {
        self.seniority
    }

    pub fn location(&self) -> &str {
        &self.location
    }

    pub fn remote_preference(&self) -> RemotePreference {
        self.remote_preference
    }

    pub fn salary_expectation(&self) -> Option<i64> {
        self.salary_expectation
    }

    pub fn status(&self) -> CandidateStatus {
        self.status
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn validate(p: CandidateProfile) -> Result<Valid, CandidateError> {
    let name = p.name.trim();
    if name.is_empty() {
        return Err(CandidateError::EmptyName);
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(CandidateError::NameTooLong { max: MAX_NAME_LEN });
    }
    let email = match p.email.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(e) => {
            let ok = e.len() <= MAX_EMAIL_LEN
                && !e.contains(char::is_whitespace)
                && e.split_once('@')
                    .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
            if !ok {
                return Err(CandidateError::InvalidEmail { max: MAX_EMAIL_LEN });
            }
            Some(e.to_lowercase())
        }
    };
    let skills = skills(&p.skills)?;
    let location = p.location.trim();
    if location.chars().count() > MAX_LOCATION_LEN {
        return Err(CandidateError::LocationTooLong {
            max: MAX_LOCATION_LEN,
        });
    }
    if p.salary_expectation
        .is_some_and(|s| !(0..=MAX_SALARY).contains(&s))
    {
        return Err(CandidateError::InvalidSalary { max: MAX_SALARY });
    }
    let notes = p.notes.trim();
    if notes.chars().count() > MAX_NOTES_LEN {
        return Err(CandidateError::NotesTooLong { max: MAX_NOTES_LEN });
    }
    Ok(Valid(CandidateProfile {
        name: name.to_string(),
        email,
        skills,
        location: location.to_string(),
        notes: notes.to_string(),
        ..p
    }))
}

/// Trimmed, blanks dropped, duplicates (ignoring case) dropped keeping the first spelling.
fn skills(raw: &[String]) -> Result<Vec<String>, CandidateError> {
    let invalid = CandidateError::InvalidSkills {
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

    fn profile(name: &str) -> CandidateProfile {
        CandidateProfile {
            name: name.into(),
            email: None,
            skills: vec![],
            seniority: Seniority::Mid,
            location: String::new(),
            remote_preference: RemotePreference::Hybrid,
            salary_expectation: None,
            status: CandidateStatus::Active,
            notes: String::new(),
        }
    }

    fn register(p: CandidateProfile) -> Result<Candidate, CandidateError> {
        Candidate::register(
            CandidateId::new(),
            RegisterCandidate { profile: p },
            Utc::now(),
        )
        .map(|(c, _)| c)
    }

    #[test]
    fn register_trims_and_bounds_the_name() {
        assert_eq!(register(profile("  Ada ")).unwrap().name(), "Ada");
        assert_eq!(register(profile("   ")), Err(CandidateError::EmptyName));
        assert_eq!(
            register(profile(&"x".repeat(MAX_NAME_LEN + 1))),
            Err(CandidateError::NameTooLong { max: MAX_NAME_LEN })
        );
    }

    #[test]
    fn skills_are_trimmed_and_deduplicated_ignoring_case() {
        let c = register(CandidateProfile {
            skills: vec![" Rust".into(), "rust".into(), "".into(), "React ".into()],
            ..profile("Ada")
        })
        .unwrap();
        assert_eq!(c.skills(), ["Rust", "React"]);
    }

    #[test]
    fn email_is_optional_but_must_look_like_one() {
        let blank = register(CandidateProfile {
            email: Some(" ".into()),
            ..profile("Ada")
        });
        assert_eq!(blank.unwrap().email(), None);
        let bad = register(CandidateProfile {
            email: Some("nope".into()),
            ..profile("Ada")
        });
        assert!(matches!(bad, Err(CandidateError::InvalidEmail { .. })));
        let good = register(CandidateProfile {
            email: Some(" Ada@Example.com ".into()),
            ..profile("Ada")
        });
        assert_eq!(good.unwrap().email(), Some("ada@example.com"));
    }

    #[test]
    fn a_negative_salary_is_refused() {
        let bad = register(CandidateProfile {
            salary_expectation: Some(-1),
            ..profile("Ada")
        });
        assert!(matches!(bad, Err(CandidateError::InvalidSalary { .. })));
    }

    #[test]
    fn a_rejected_update_leaves_the_candidate_unchanged() {
        let mut c = register(profile("Ada")).unwrap();
        let before = c.clone();
        let result = c.update(UpdateCandidate {
            candidate_id: c.id(),
            profile: profile(""),
        });
        assert_eq!(result, Err(CandidateError::EmptyName));
        assert_eq!(c, before);
        assert_eq!(
            c.update(UpdateCandidate {
                candidate_id: c.id(),
                profile: profile("Grace"),
            }),
            Ok(CandidateEvent::Updated)
        );
    }
}
