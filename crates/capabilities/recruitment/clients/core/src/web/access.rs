use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("create_client", "client", "create"),
    Performs::new("get_client", "client", "view"),
    Performs::new("update_client", "client", "update"),
    Performs::new("list_clients", "client", "list"),
    Performs::new("search_clients", "client", "search"),
];
