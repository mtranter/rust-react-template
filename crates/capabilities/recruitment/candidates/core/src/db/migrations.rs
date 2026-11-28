use app_db::ModuleMigrations;
use sqlx::migrate::Migrator;

pub const SCHEMA: &str = "candidates";

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        schema: SCHEMA,
        migrator: &MIGRATOR,
    }
}
