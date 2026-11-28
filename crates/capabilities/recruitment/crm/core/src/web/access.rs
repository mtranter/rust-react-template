use app_web::Performs;

/// The action each operation performs, as an admin granting it sees it.
pub const OPERATIONS: &[Performs] = &[
    Performs::new("log_activity", "activity", "log"),
    Performs::new("get_activity", "activity", "view"),
    Performs::new("edit_activity", "activity", "edit"),
    Performs::new("delete_activity", "activity", "delete"),
    Performs::new("list_activities", "activity", "list"),
    Performs::new("search_crm_subjects", "activity", "log"),
    Performs::new("create_task", "task", "create"),
    Performs::new("get_task", "task", "view"),
    Performs::new("edit_task", "task", "edit"),
    Performs::new("set_task_done", "task", "complete"),
    Performs::new("list_tasks", "task", "list"),
    Performs::new("list_my_tasks", "task", "list"),
    Performs::new("open_lead", "lead", "open"),
    Performs::new("get_lead", "lead", "view"),
    Performs::new("edit_lead", "lead", "edit"),
    Performs::new("move_lead", "lead", "move"),
    Performs::new("convert_lead", "lead", "convert"),
    Performs::new("list_leads", "lead", "list"),
];
