//! Terminal UI for board-rs using ratatui.
//!
//! This crate provides a k9s-style terminal interface for managing
//! the Kanban board with vim-style navigation.

mod app;
mod event;
mod run;
mod ui;

pub use run::run;
