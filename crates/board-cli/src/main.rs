//! CLI entry point for board-rs.

use board_app::{BoardService, CardService, ColumnService, CreateCardCommand, GitService};
use board_domain::{CardType, Id, Priority, WorkflowType};
use board_sqlite::{init_database, SqliteUnitOfWork};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;

/// Resolve a card reference - either UUID or #N format (requires board_id for #N)
async fn resolve_card_ref(
    card_service: &CardService,
    reference: &str,
    board_id: Option<Id>,
) -> Result<Id, Box<dyn std::error::Error>> {
    if reference.starts_with('#') {
        let board_id = board_id.ok_or("Board ID is required when using #N format")?;
        let short_id: i32 = reference[1..]
            .parse()
            .map_err(|_| format!("Invalid short ID: {}", reference))?;
        let card = card_service
            .get_by_short_id(board_id, short_id)
            .await?
            .ok_or_else(|| format!("Card {} not found on this board", reference))?;
        Ok(card.id)
    } else {
        Ok(reference.parse()?)
    }
}

fn default_database_path() -> PathBuf {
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

#[derive(Parser)]
#[command(name = "board")]
#[command(about = "A local Kanban board for LLM agent coordination", long_about = None)]
struct Cli {
    /// Path to the database file (defaults to ~/.board-rs/board.db)
    #[arg(short, long)]
    database: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Launch the terminal UI
    Tui,
    /// Board management commands
    Board {
        #[command(subcommand)]
        action: BoardCommands,
    },
    /// Column management commands
    Column {
        #[command(subcommand)]
        action: ColumnCommands,
    },
    /// Card management commands
    Card {
        #[command(subcommand)]
        action: CardCommands,
    },
    /// Git reference management commands
    Git {
        #[command(subcommand)]
        action: GitCommands,
    },
}

#[derive(Subcommand)]
enum BoardCommands {
    /// Create a new board
    Create {
        /// Name of the board
        name: String,
        /// Description of the board
        #[arg(short, long)]
        description: Option<String>,
        /// Workflow type: 'sequential' (cards move to adjacent columns only) or 'free' (cards move anywhere)
        #[arg(short, long, default_value = "sequential")]
        workflow: String,
    },
    /// List all boards
    List,
    /// Show a board with its columns and cards
    Show {
        /// Board ID
        id: String,
    },
    /// Delete a board
    Delete {
        /// Board ID
        id: String,
    },
}

#[derive(Subcommand)]
enum ColumnCommands {
    /// List columns for a board
    List {
        /// Board ID
        board_id: String,
    },
}

#[derive(Subcommand)]
enum CardCommands {
    /// Create a new card
    Add {
        /// Column ID to add the card to
        column_id: String,
        /// Title of the card
        title: String,
        /// Description of the card
        #[arg(short, long)]
        description: Option<String>,
        /// Priority (low, medium, high, critical)
        #[arg(short, long, default_value = "medium")]
        priority: String,
        /// Card type (epic, feature, story, task, bug)
        #[arg(short = 't', long = "type", default_value = "task")]
        card_type: String,
        /// Parent card ID
        #[arg(long)]
        parent: Option<String>,
        /// Assignee
        #[arg(short, long)]
        assignee: Option<String>,
    },
    /// Set a card's parent
    SetParent {
        /// Card ID (UUID or #N with --board)
        card_id: String,
        /// Parent card ID (or "none" to clear)
        parent: String,
        /// Board ID (required when using #N format)
        #[arg(short, long)]
        board: Option<String>,
    },
    /// List child cards
    Children {
        /// Parent card ID (UUID or #N with --board)
        card_id: String,
        /// Board ID (required when using #N format)
        #[arg(short, long)]
        board: Option<String>,
    },
    /// List cards in a column or board
    List {
        /// Board ID
        #[arg(short, long)]
        board_id: Option<String>,
        /// Column ID
        #[arg(short, long)]
        column_id: Option<String>,
    },
    /// Show card details
    Show {
        /// Card ID (UUID or #N with --board)
        id: String,
        /// Board ID (required when using #N format)
        #[arg(short, long)]
        board: Option<String>,
    },
    /// Move a card to a different column
    Move {
        /// Card ID (UUID or #N with --board)
        card_id: String,
        /// Target column ID
        column_id: String,
        /// Position in the column (0 = top)
        #[arg(short, long, default_value = "0")]
        position: i32,
        /// Board ID (required when using #N format)
        #[arg(long)]
        board: Option<String>,
    },
    /// Delete a card
    Delete {
        /// Card ID (UUID or #N with --board)
        id: String,
        /// Board ID (required when using #N format)
        #[arg(short, long)]
        board: Option<String>,
    },
}

#[derive(Subcommand)]
enum GitCommands {
    /// Link a git commit to a card
    Link {
        /// Card ID (UUID or #N with --board)
        card_id: String,
        /// Git commit hash
        commit_hash: String,
        /// Branch name (optional)
        #[arg(short, long)]
        branch: Option<String>,
        /// Board ID (required when using #N format)
        #[arg(long)]
        board: Option<String>,
    },
    /// List git commits linked to a card
    List {
        /// Card ID (UUID or #N with --board)
        card_id: String,
        /// Board ID (required when using #N format)
        #[arg(short, long)]
        board: Option<String>,
    },
    /// Unlink a git reference from a card
    Unlink {
        /// Git reference ID
        ref_id: String,
    },
    /// Find cards linked to a commit
    Find {
        /// Commit hash (full or partial)
        commit_hash: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Initialize database
    let db_path = cli.database.unwrap_or_else(default_database_path);
    let pool = init_database(&db_path).await?;
    let uow = Arc::new(SqliteUnitOfWork::new(pool));

    // Create services
    let board_service = BoardService::new(uow.clone());
    let card_service = CardService::new(uow.clone());
    let column_service = ColumnService::new(uow.clone());
    let git_service = GitService::new(uow.clone());

    match cli.command {
        Commands::Tui => {
            board_tui::run(uow).await?;
        }
        Commands::Board { action } => match action {
            BoardCommands::Create { name, description, workflow } => {
                let workflow_type: WorkflowType = workflow.parse().map_err(|e: String| e)?;
                let board = board_service.create_board(name, description, Some(workflow_type)).await?;
                println!("Created board: {} ({}) [workflow: {}]", board.name, board.id, board.workflow_type);
            }
            BoardCommands::List => {
                let boards = board_service.list_boards().await?;
                if boards.is_empty() {
                    println!("No boards found. Create one with: board board create <name>");
                } else {
                    println!("{:<38} {:<30} {}", "ID", "NAME", "CREATED");
                    println!("{}", "-".repeat(80));
                    for board in boards {
                        println!(
                            "{:<38} {:<30} {}",
                            board.id,
                            truncate(&board.name, 28),
                            board.created_at.format("%Y-%m-%d %H:%M")
                        );
                    }
                }
            }
            BoardCommands::Show { id } => {
                let board_id: Id = id.parse()?;
                match board_service.get_board_full(board_id).await? {
                    Some(view) => {
                        println!("Board: {} ({})", view.board.name, view.board.id);
                        println!("Workflow: {}", view.board.workflow_type);
                        if let Some(desc) = &view.board.description {
                            println!("Description: {}", desc);
                        }
                        println!();

                        for column in &view.columns {
                            let cards_in_col: Vec<_> = view
                                .cards
                                .iter()
                                .filter(|c| c.column_id == column.id)
                                .collect();

                            println!("== {} ({} cards) ==", column.name, cards_in_col.len());
                            for card in cards_in_col {
                                let priority_marker = match card.priority {
                                    Priority::Critical => "!!!",
                                    Priority::High => "!!",
                                    Priority::Medium => "!",
                                    Priority::Low => "",
                                };
                                println!(
                                    "  #{:<3} [{}] [{:^3}] {}",
                                    card.short_id,
                                    card.card_type.short(),
                                    priority_marker,
                                    card.title
                                );
                            }
                            println!();
                        }
                    }
                    None => {
                        eprintln!("Board not found: {}", id);
                    }
                }
            }
            BoardCommands::Delete { id } => {
                let board_id: Id = id.parse()?;
                board_service.delete_board(board_id).await?;
                println!("Deleted board: {}", id);
            }
        },
        Commands::Column { action } => match action {
            ColumnCommands::List { board_id } => {
                let board_id: Id = board_id.parse()?;
                let columns = column_service.list_by_board(board_id).await?;
                if columns.is_empty() {
                    println!("No columns found for this board.");
                } else {
                    println!("{:<38} {:<20} {}", "ID", "NAME", "POSITION");
                    println!("{}", "-".repeat(70));
                    for column in columns {
                        println!("{:<38} {:<20} {}", column.id, column.name, column.position);
                    }
                }
            }
        },
        Commands::Card { action } => match action {
            CardCommands::Add {
                column_id,
                title,
                description,
                priority,
                card_type,
                parent,
                assignee,
            } => {
                let column_id: Id = column_id.parse()?;
                let priority: Priority = priority.parse().map_err(|e: String| e)?;
                let card_type: CardType = card_type.parse().map_err(|e: String| e)?;
                let parent_id: Option<Id> = parent
                    .map(|p| p.parse())
                    .transpose()?;

                let cmd = CreateCardCommand {
                    column_id,
                    title: title.clone(),
                    description,
                    priority: Some(priority),
                    card_type: Some(card_type),
                    parent_id,
                    assignee,
                    actor: "cli".to_string(),
                };

                let card = card_service.create_card(cmd).await?;
                println!("Created [{}] card: {} ({})", card.card_type.short(), title, card.id);
            }
            CardCommands::SetParent { card_id, parent, board } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let card_id = resolve_card_ref(&card_service, &card_id, board_id).await?;
                let parent_id = if parent.to_lowercase() == "none" {
                    None
                } else {
                    Some(resolve_card_ref(&card_service, &parent, board_id).await?)
                };
                let card = card_service.set_parent(card_id, parent_id, "cli".to_string()).await?;
                match card.parent_id {
                    Some(pid) => println!("Set parent of #{} to {}", card.short_id, pid),
                    None => println!("Cleared parent of #{}", card.short_id),
                }
            }
            CardCommands::Children { card_id, board } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let card_id = resolve_card_ref(&card_service, &card_id, board_id).await?;
                let children = card_service.list_children(card_id).await?;
                if children.is_empty() {
                    println!("No child cards found.");
                } else {
                    println!("{:<6} {:<5} {:<10} {}", "#ID", "TYPE", "STATUS", "TITLE");
                    println!("{}", "-".repeat(80));
                    for card in children {
                        println!(
                            "#{:<5} [{}]   {:<10} {}",
                            card.short_id,
                            card.card_type.short(),
                            card.status,
                            truncate(&card.title, 30)
                        );
                    }
                }
            }
            CardCommands::List { board_id, column_id } => {
                let cards = if let Some(col_id) = column_id {
                    let col_id: Id = col_id.parse()?;
                    card_service.list_by_column(col_id).await?
                } else if let Some(board_id) = board_id {
                    let board_id: Id = board_id.parse()?;
                    card_service.list_by_board(board_id).await?
                } else {
                    eprintln!("Please specify --board-id or --column-id");
                    return Ok(());
                };

                if cards.is_empty() {
                    println!("No cards found.");
                } else {
                    println!(
                        "{:<6} {:<5} {:<8} {:<10} {}",
                        "#ID", "TYPE", "PRIORITY", "STATUS", "TITLE"
                    );
                    println!("{}", "-".repeat(90));
                    for card in cards {
                        println!(
                            "#{:<5} [{}]   {:<8} {:<10} {}",
                            card.short_id,
                            card.card_type.short(),
                            card.priority.to_string(),
                            card.status.to_string(),
                            truncate(&card.title, 40)
                        );
                    }
                }
            }
            CardCommands::Show { id, board } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let card_id = resolve_card_ref(&card_service, &id, board_id).await?;
                match card_service.get_card(card_id).await? {
                    Some(card) => {
                        println!("Card: #{} ({})", card.short_id, card.id);
                        println!("Type: {}", card.card_type);
                        println!("Title: {}", card.title);
                        println!("Priority: {}", card.priority);
                        println!("Status: {}", card.status);
                        if let Some(desc) = &card.description {
                            println!("Description: {}", desc);
                        }
                        if let Some(assignee) = &card.assignee {
                            println!("Assignee: {}", assignee);
                        }
                        if let Some(parent) = &card.parent_id {
                            println!("Parent: {}", parent);
                        }
                        println!("Created: {}", card.created_at.format("%Y-%m-%d %H:%M"));
                        println!("Updated: {}", card.updated_at.format("%Y-%m-%d %H:%M"));
                    }
                    None => {
                        eprintln!("Card not found: {}", id);
                    }
                }
            }
            CardCommands::Move {
                card_id,
                column_id,
                position,
                board,
            } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let resolved_card_id = resolve_card_ref(&card_service, &card_id, board_id).await?;
                let column_id: Id = column_id.parse()?;
                card_service
                    .move_card(resolved_card_id, column_id, position, "cli".to_string())
                    .await?;
                println!("Moved card {} to column {}", card_id, column_id);
            }
            CardCommands::Delete { id, board } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let card_id = resolve_card_ref(&card_service, &id, board_id).await?;
                card_service.delete_card(card_id).await?;
                println!("Deleted card: {}", id);
            }
        },
        Commands::Git { action } => match action {
            GitCommands::Link {
                card_id,
                commit_hash,
                branch,
                board,
            } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let resolved_card_id = resolve_card_ref(&card_service, &card_id, board_id).await?;
                let git_ref = git_service
                    .link_commit(resolved_card_id, commit_hash.clone(), branch.clone(), "cli".to_string())
                    .await?;
                println!(
                    "Linked commit {} to card {}",
                    git_ref.short_hash, card_id
                );
                if let Some(branch) = branch {
                    println!("Branch: {}", branch);
                }
            }
            GitCommands::List { card_id, board } => {
                let board_id: Option<Id> = board.map(|b| b.parse()).transpose()?;
                let resolved_card_id = resolve_card_ref(&card_service, &card_id, board_id).await?;
                let refs = git_service.list_commits(resolved_card_id).await?;
                if refs.is_empty() {
                    println!("No git references found for this card.");
                } else {
                    println!(
                        "{:<38} {:<10} {:<20} {}",
                        "REF ID", "HASH", "BRANCH", "CREATED"
                    );
                    println!("{}", "-".repeat(90));
                    for git_ref in refs {
                        println!(
                            "{:<38} {:<10} {:<20} {}",
                            git_ref.id,
                            git_ref.short_hash,
                            git_ref.branch_name.as_deref().unwrap_or("-"),
                            git_ref.created_at.format("%Y-%m-%d %H:%M")
                        );
                    }
                }
            }
            GitCommands::Unlink { ref_id } => {
                let ref_id: Id = ref_id.parse()?;
                git_service.unlink_commit(ref_id, "cli".to_string()).await?;
                println!("Unlinked git reference: {}", ref_id);
            }
            GitCommands::Find { commit_hash } => {
                let refs = git_service.find_by_commit(&commit_hash).await?;
                if refs.is_empty() {
                    println!("No cards found linked to commit: {}", commit_hash);
                } else {
                    println!("{:<38} {:<38} {:<10}", "CARD ID", "REF ID", "HASH");
                    println!("{}", "-".repeat(90));
                    for git_ref in refs {
                        println!(
                            "{:<38} {:<38} {:<10}",
                            git_ref.card_id, git_ref.id, git_ref.short_hash
                        );
                    }
                }
            }
        },
    }

    Ok(())
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() > max_len {
        format!("{}...", &s[..max_len - 3])
    } else {
        s.to_string()
    }
}
