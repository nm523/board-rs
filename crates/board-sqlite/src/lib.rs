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
    // Read and execute migration file
    let migration_sql = include_str!("../../../migrations/001_initial_schema.sql");
    sqlx::raw_sql(migration_sql).execute(pool).await?;
    Ok(())
}
