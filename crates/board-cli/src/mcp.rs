//! MCP server binary for board-rs.
//!
//! This binary runs the board-rs MCP server over stdio,
//! allowing LLM agents to interact with the Kanban board.

use board_mcp::BoardMcpServer;
use board_sqlite::{init_database, SqliteUnitOfWork};
use rmcp::{transport::stdio, ServiceExt};
use std::path::PathBuf;
use std::sync::Arc;

fn get_database_path() -> PathBuf {
    // Check for BOARD_DATABASE environment variable
    if let Ok(path) = std::env::var("BOARD_DATABASE") {
        return PathBuf::from(path);
    }

    // Default to ~/.board-rs/board.db
    if let Some(home) = dirs_next::home_dir() {
        let board_dir = home.join(".board-rs");
        std::fs::create_dir_all(&board_dir).ok();
        return board_dir.join("board.db");
    }

    // Fallback to current directory
    PathBuf::from("board.db")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize database
    let db_path = get_database_path();
    let pool = init_database(&db_path).await?;
    let uow = Arc::new(SqliteUnitOfWork::new(pool));

    // Create and run MCP server
    let server = BoardMcpServer::new(uow);
    let service = server.serve(stdio()).await?;

    // Wait for shutdown
    service.waiting().await?;

    Ok(())
}
