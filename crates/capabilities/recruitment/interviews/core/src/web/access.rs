use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("schedule_interview", "interview", "schedule"),
    Performs::new("get_interview", "interview", "view"),
    Performs::new("reschedule_interview", "interview", "reschedule"),
    Performs::new("cancel_interview", "interview", "cancel"),
    Performs::new("record_interview_outcome", "interview", "recordOutcome"),
    Performs::new("list_interviews", "interview", "list"),
];
