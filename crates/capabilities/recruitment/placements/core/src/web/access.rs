use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("get_placement", "placement", "view"),
    Performs::new("update_placement", "placement", "update"),
    Performs::new("list_placements", "placement", "list"),
    Performs::new("placement_revenue", "placement", "report"),
];
