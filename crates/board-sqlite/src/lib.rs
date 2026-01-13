//! SQLite implementation of the repository traits.

mod repositories;

pub use repositories::*;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::Path;
use std::str::FromStr;

/// Initialize the database with migrations.
pub async fn init_database(database_path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let database_url = format!("sqlite:{}?mode=rwc", database_path.display());

    let options = SqliteConnectOptions::from_str(&database_url)?
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Run migrations
    run_migrations(&pool).await?;

    Ok(pool)
}

/// Run database migrations.
async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // Create migrations tracking table
    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS _migrations (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(pool)
    .await?;

    // Run all migrations in order
    let migrations: &[(&str, &str)] = &[
        ("001_initial_schema", include_str!("../../../migrations/001_initial_schema.sql")),
        ("002_git_references", include_str!("../../../migrations/002_git_references.sql")),
        ("003_card_hierarchy", include_str!("../../../migrations/003_card_hierarchy.sql")),
        ("004_short_ids", include_str!("../../../migrations/004_short_ids.sql")),
        ("005_workflow_type", include_str!("../../../migrations/005_workflow_type.sql")),
        ("006_backfill_short_ids", include_str!("../../../migrations/006_backfill_short_ids.sql")),
    ];

    for (name, sql) in migrations {
        // Check if migration already applied
        let applied: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM _migrations WHERE name = ?",
        )
        .bind(name)
        .fetch_optional(pool)
        .await?;

        if applied.is_none() {
            sqlx::raw_sql(sql).execute(pool).await?;
            sqlx::query("INSERT INTO _migrations (name) VALUES (?)")
                .bind(name)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}
