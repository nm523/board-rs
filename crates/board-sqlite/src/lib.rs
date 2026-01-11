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
    // Run all migrations in order
    let migrations = [
        include_str!("../../../migrations/001_initial_schema.sql"),
        include_str!("../../../migrations/002_git_references.sql"),
    ];

    for migration in migrations {
        sqlx::raw_sql(migration).execute(pool).await?;
    }
    Ok(())
}
