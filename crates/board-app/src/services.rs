//! Application services containing use-case logic.
//!
//! These services orchestrate domain operations and provide
//! the interface used by both TUI and MCP.

use board_domain::{
    Activity, ActivityAction, Board, Card, CardStatus, Column, Comment, GitReference, Id, Priority,
    RepoResult, UnitOfWork,
};
use std::sync::Arc;

/// View model for a complete board with all its data.
#[derive(Debug)]
pub struct BoardView {
    pub board: Board,
    pub columns: Vec<Column>,
    pub cards: Vec<Card>,
}

/// Service for board-level operations.
pub struct BoardService {
    uow: Arc<dyn UnitOfWork>,
}

impl BoardService {
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self { uow }
    }

    /// Create a new board with default columns.
    pub async fn create_board(
        &self,
        name: String,
        description: Option<String>,
    ) -> RepoResult<Board> {
        let board = Board::new(name, description);
        self.uow.boards().create(&board).await?;

        // Create default Kanban columns
        let default_columns = ["Backlog", "To Do", "In Progress", "Review", "Done"];
        for (pos, col_name) in default_columns.iter().enumerate() {
            let column = Column::new(board.id, *col_name, pos as i32);
            self.uow.columns().create(&column).await?;
        }

        Ok(board)
    }

    /// Get a board by ID.
    pub async fn get_board(&self, id: Id) -> RepoResult<Option<Board>> {
        self.uow.boards().get_by_id(id).await
    }

    /// List all boards.
    pub async fn list_boards(&self) -> RepoResult<Vec<Board>> {
        self.uow.boards().list_all().await
    }

    /// Get a complete board view with columns and cards.
    pub async fn get_board_full(&self, board_id: Id) -> RepoResult<Option<BoardView>> {
        let board = match self.uow.boards().get_by_id(board_id).await? {
            Some(b) => b,
            None => return Ok(None),
        };

        let columns = self.uow.columns().list_by_board(board_id).await?;
        let cards = self.uow.cards().list_by_board(board_id).await?;

        Ok(Some(BoardView {
            board,
            columns,
            cards,
        }))
    }

    /// Delete a board and all its contents.
    pub async fn delete_board(&self, id: Id) -> RepoResult<()> {
        self.uow.boards().delete(id).await
    }
}

/// Command for creating a new card.
#[derive(Debug)]
pub struct CreateCardCommand {
    pub column_id: Id,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub assignee: Option<String>,
    pub actor: String,
}

/// Command for updating a card.
#[derive(Debug, Default)]
pub struct UpdateCardCommand {
    pub title: Option<String>,
    pub description: Option<Option<String>>,
    pub priority: Option<Priority>,
    pub status: Option<CardStatus>,
    pub assignee: Option<Option<String>>,
}

/// Service for card operations.
pub struct CardService {
    uow: Arc<dyn UnitOfWork>,
}

impl CardService {
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self { uow }
    }

    /// Create a new card.
    pub async fn create_card(&self, cmd: CreateCardCommand) -> RepoResult<Card> {
        let mut card = Card::new(cmd.column_id, cmd.title);

        if let Some(desc) = cmd.description {
            card = card.with_description(desc);
        }
        if let Some(priority) = cmd.priority {
            card = card.with_priority(priority);
        }
        if let Some(assignee) = cmd.assignee {
            card = card.with_assignee(assignee);
        }

        self.uow.cards().create(&card).await?;

        // Record activity
        let activity = Activity::new(card.id, cmd.actor, ActivityAction::Created);
        self.uow.activities().record(&activity).await?;

        Ok(card)
    }

    /// Get a card by ID.
    pub async fn get_card(&self, id: Id) -> RepoResult<Option<Card>> {
        self.uow.cards().get_by_id(id).await
    }

    /// List cards in a column.
    pub async fn list_by_column(&self, column_id: Id) -> RepoResult<Vec<Card>> {
        self.uow.cards().list_by_column(column_id).await
    }

    /// List all cards on a board.
    pub async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Card>> {
        self.uow.cards().list_by_board(board_id).await
    }

    /// Update a card's details.
    pub async fn update_card(
        &self,
        card_id: Id,
        cmd: UpdateCardCommand,
        actor: String,
    ) -> RepoResult<Card> {
        let mut card = self
            .uow
            .cards()
            .get_by_id(card_id)
            .await?
            .ok_or_else(|| board_domain::RepoError::NotFound(format!("card {}", card_id)))?;

        let old_status = card.status;
        let old_assignee = card.assignee.clone();

        if let Some(title) = cmd.title {
            card.title = title;
        }
        if let Some(description) = cmd.description {
            card.description = description;
        }
        if let Some(priority) = cmd.priority {
            card.priority = priority;
        }
        if let Some(status) = cmd.status {
            card.status = status;
        }
        if let Some(assignee) = cmd.assignee {
            card.assignee = assignee;
        }

        card.updated_at = chrono::Utc::now();
        self.uow.cards().update(&card).await?;

        // Record status change activity if applicable
        if old_status != card.status {
            let activity = Activity::new(
                card.id,
                &actor,
                ActivityAction::StatusChanged {
                    old_status,
                    new_status: card.status,
                },
            );
            self.uow.activities().record(&activity).await?;
        }

        // Record assignee change activity if applicable
        if old_assignee != card.assignee {
            let activity = Activity::new(
                card.id,
                &actor,
                ActivityAction::AssigneeChanged {
                    old_assignee,
                    new_assignee: card.assignee.clone(),
                },
            );
            self.uow.activities().record(&activity).await?;
        }

        Ok(card)
    }

    /// Move a card to a different column.
    pub async fn move_card(
        &self,
        card_id: Id,
        to_column_id: Id,
        position: i32,
        actor: String,
    ) -> RepoResult<()> {
        let card = self
            .uow
            .cards()
            .get_by_id(card_id)
            .await?
            .ok_or_else(|| board_domain::RepoError::NotFound(format!("card {}", card_id)))?;

        let from_column = card.column_id;

        self.uow
            .cards()
            .move_to_column(card_id, to_column_id, position)
            .await?;

        // Record move activity
        let activity = Activity::new(
            card_id,
            actor,
            ActivityAction::Moved {
                from_column,
                to_column: to_column_id,
            },
        );
        self.uow.activities().record(&activity).await?;

        Ok(())
    }

    /// Delete a card.
    pub async fn delete_card(&self, id: Id) -> RepoResult<()> {
        self.uow.cards().delete(id).await
    }

    /// Add a comment to a card.
    pub async fn add_comment(
        &self,
        card_id: Id,
        author: String,
        content: String,
    ) -> RepoResult<Comment> {
        let comment = Comment::new(card_id, &author, content);
        self.uow.comments().create(&comment).await?;

        // Record activity
        let activity = Activity::new(card_id, author, ActivityAction::Commented);
        self.uow.activities().record(&activity).await?;

        Ok(comment)
    }

    /// Get comments for a card.
    pub async fn get_comments(&self, card_id: Id) -> RepoResult<Vec<Comment>> {
        self.uow.comments().list_by_card(card_id).await
    }
}

/// Service for column operations.
pub struct ColumnService {
    uow: Arc<dyn UnitOfWork>,
}

impl ColumnService {
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self { uow }
    }

    /// List columns for a board.
    pub async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Column>> {
        self.uow.columns().list_by_board(board_id).await
    }

    /// Create a new column.
    pub async fn create_column(
        &self,
        board_id: Id,
        name: String,
        position: i32,
    ) -> RepoResult<Column> {
        let column = Column::new(board_id, name, position);
        self.uow.columns().create(&column).await?;
        Ok(column)
    }

    /// Delete a column.
    pub async fn delete_column(&self, id: Id) -> RepoResult<()> {
        self.uow.columns().delete(id).await
    }
}

/// Service for git reference operations.
pub struct GitService {
    uow: Arc<dyn UnitOfWork>,
}

impl GitService {
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self { uow }
    }

    /// Link a git commit to a card.
    pub async fn link_commit(
        &self,
        card_id: Id,
        commit_hash: String,
        branch_name: Option<String>,
        actor: String,
    ) -> RepoResult<GitReference> {
        // Verify card exists
        self.uow
            .cards()
            .get_by_id(card_id)
            .await?
            .ok_or_else(|| board_domain::RepoError::NotFound(format!("card {}", card_id)))?;

        let git_ref = GitReference::new(card_id, commit_hash.clone(), branch_name.clone());
        self.uow.git_references().create(&git_ref).await?;

        // Record activity
        let activity = Activity::new(
            card_id,
            actor,
            ActivityAction::GitCommitLinked {
                commit_hash,
                branch_name,
            },
        );
        self.uow.activities().record(&activity).await?;

        Ok(git_ref)
    }

    /// List all git references for a card.
    pub async fn list_commits(&self, card_id: Id) -> RepoResult<Vec<GitReference>> {
        self.uow.git_references().list_by_card(card_id).await
    }

    /// Find cards linked to a specific commit.
    pub async fn find_by_commit(&self, commit_hash: &str) -> RepoResult<Vec<GitReference>> {
        self.uow.git_references().find_by_commit(commit_hash).await
    }

    /// Unlink a git reference from a card.
    pub async fn unlink_commit(&self, ref_id: Id, actor: String) -> RepoResult<()> {
        let git_ref = self
            .uow
            .git_references()
            .get_by_id(ref_id)
            .await?
            .ok_or_else(|| board_domain::RepoError::NotFound(format!("git reference {}", ref_id)))?;

        let card_id = git_ref.card_id;
        let commit_hash = git_ref.commit_hash.clone();

        self.uow.git_references().delete(ref_id).await?;

        // Record activity
        let activity = Activity::new(
            card_id,
            actor,
            ActivityAction::GitCommitUnlinked { commit_hash },
        );
        self.uow.activities().record(&activity).await?;

        Ok(())
    }
}
