//! CLI entry point for board-rs.

use board_app::{BoardService, CardService, ColumnService, CreateCardCommand, GitService};
use board_domain::{Id, Priority};
use board_sqlite::{init_database, SqliteUnitOfWork};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;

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
        /// Assignee
        #[arg(short, long)]
        assignee: Option<String>,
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
        /// Card ID
        id: String,
    },
    /// Move a card to a different column
    Move {
        /// Card ID
        card_id: String,
        /// Target column ID
        column_id: String,
        /// Position in the column (0 = top)
        #[arg(short, long, default_value = "0")]
        position: i32,
    },
    /// Delete a card
    Delete {
        /// Card ID
        id: String,
    },
}

#[derive(Subcommand)]
enum GitCommands {
    /// Link a git commit to a card
    Link {
        /// Card ID
        card_id: String,
        /// Git commit hash
        commit_hash: String,
        /// Branch name (optional)
        #[arg(short, long)]
        branch: Option<String>,
    },
    /// List git commits linked to a card
    List {
        /// Card ID
        card_id: String,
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
            BoardCommands::Create { name, description } => {
                let board = board_service.create_board(name, description).await?;
                println!("Created board: {} ({})", board.name, board.id);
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
                                    "  [{:^3}] {} - {}",
                                    priority_marker,
                                    truncate(&card.id.to_string(), 8),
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
                assignee,
            } => {
                let column_id: Id = column_id.parse()?;
                let priority: Priority = priority.parse().map_err(|e: String| e)?;

                let cmd = CreateCardCommand {
                    column_id,
                    title: title.clone(),
                    description,
                    priority: Some(priority),
                    assignee,
                    actor: "cli".to_string(),
                };

                let card = card_service.create_card(cmd).await?;
                println!("Created card: {} ({})", title, card.id);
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
                        "{:<38} {:<8} {:<10} {}",
                        "ID", "PRIORITY", "STATUS", "TITLE"
                    );
                    println!("{}", "-".repeat(90));
                    for card in cards {
                        println!(
                            "{:<38} {:<8} {:<10} {}",
                            card.id,
                            card.priority.to_string(),
                            card.status.to_string(),
                            truncate(&card.title, 40)
                        );
                    }
                }
            }
            CardCommands::Show { id } => {
                let card_id: Id = id.parse()?;
                match card_service.get_card(card_id).await? {
                    Some(card) => {
                        println!("Card: {}", card.id);
                        println!("Title: {}", card.title);
                        println!("Priority: {}", card.priority);
                        println!("Status: {}", card.status);
                        if let Some(desc) = &card.description {
                            println!("Description: {}", desc);
                        }
                        if let Some(assignee) = &card.assignee {
                            println!("Assignee: {}", assignee);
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
            } => {
                let card_id: Id = card_id.parse()?;
                let column_id: Id = column_id.parse()?;
                card_service
                    .move_card(card_id, column_id, position, "cli".to_string())
                    .await?;
                println!("Moved card {} to column {}", card_id, column_id);
            }
            CardCommands::Delete { id } => {
                let card_id: Id = id.parse()?;
                card_service.delete_card(card_id).await?;
                println!("Deleted card: {}", id);
            }
        },
        Commands::Git { action } => match action {
            GitCommands::Link {
                card_id,
                commit_hash,
                branch,
            } => {
                let card_id: Id = card_id.parse()?;
                let git_ref = git_service
                    .link_commit(card_id, commit_hash.clone(), branch.clone(), "cli".to_string())
                    .await?;
                println!(
                    "Linked commit {} to card {}",
                    git_ref.short_hash, card_id
                );
                if let Some(branch) = branch {
                    println!("Branch: {}", branch);
                }
            }
            GitCommands::List { card_id } => {
                let card_id: Id = card_id.parse()?;
                let refs = git_service.list_commits(card_id).await?;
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
