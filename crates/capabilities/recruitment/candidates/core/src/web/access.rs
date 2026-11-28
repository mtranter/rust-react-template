use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("register_candidate", "candidate", "create"),
    Performs::new("get_candidate", "candidate", "view"),
    Performs::new("update_candidate", "candidate", "update"),
    Performs::new("list_candidates", "candidate", "list"),
];
