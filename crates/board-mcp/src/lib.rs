//! MCP (Model Context Protocol) server for board-rs.
//!
//! This crate provides an MCP server that allows LLM agents to
//! interact with the Kanban board.

mod server;

pub use server::BoardMcpServer;
