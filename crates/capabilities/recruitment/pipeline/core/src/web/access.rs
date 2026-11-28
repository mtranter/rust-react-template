use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("create_application", "application", "create"),
    Performs::new("get_application", "application", "view"),
    Performs::new("move_application", "application", "move"),
    Performs::new("list_applications", "application", "list"),
];
