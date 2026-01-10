//! CLI entry point for board-rs.

use board_app::{BoardService, CardService, ColumnService, CreateCardCommand};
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
