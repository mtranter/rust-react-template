use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("open_job", "job", "create"),
    Performs::new("get_job", "job", "view"),
    Performs::new("update_job", "job", "update"),
    Performs::new("list_jobs", "job", "list"),
];
