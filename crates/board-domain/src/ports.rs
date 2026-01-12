//! Repository traits (ports) defining the contract between domain and infrastructure.
//!
//! These traits allow the domain layer to remain independent of specific
//! storage implementations.

use crate::entities::*;
use async_trait::async_trait;
use thiserror::Error;

/// Errors that can occur in repository operations.
#[derive(Error, Debug)]
pub enum RepoError {
    #[error("entity not found: {0}")]
    NotFound(String),

    #[error("database error: {0}")]
    Database(String),

    #[error("constraint violation: {0}")]
    Constraint(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("internal error: {0}")]
    Internal(String),
}

/// Result type for repository operations.
pub type RepoResult<T> = Result<T, RepoError>;

/// Repository for Board operations.
#[async_trait]
pub trait BoardRepository: Send + Sync {
    async fn create(&self, board: &Board) -> RepoResult<()>;
    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Board>>;
    async fn list_all(&self) -> RepoResult<Vec<Board>>;
    async fn update(&self, board: &Board) -> RepoResult<()>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
}

/// Repository for Column operations.
#[async_trait]
pub trait ColumnRepository: Send + Sync {
    async fn create(&self, column: &Column) -> RepoResult<()>;
    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Column>>;
    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Column>>;
    async fn update(&self, column: &Column) -> RepoResult<()>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
    async fn reorder(&self, board_id: Id, column_ids: &[Id]) -> RepoResult<()>;
}

/// Query parameters for searching cards.
#[derive(Debug, Default)]
pub struct CardQuery {
    pub board_id: Option<Id>,
    pub column_id: Option<Id>,
    pub assignee: Option<String>,
    pub status: Option<CardStatus>,
    pub priority: Option<Priority>,
    pub label_ids: Vec<Id>,
    pub text_search: Option<String>,
}

/// Repository for Card operations.
#[async_trait]
pub trait CardRepository: Send + Sync {
    async fn create(&self, card: &Card) -> RepoResult<()>;
    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Card>>;
    async fn get_by_short_id(&self, board_id: Id, short_id: i32) -> RepoResult<Option<Card>>;
    async fn get_next_short_id(&self, board_id: Id) -> RepoResult<i32>;
    async fn list_by_column(&self, column_id: Id) -> RepoResult<Vec<Card>>;
    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Card>>;
    async fn update(&self, card: &Card) -> RepoResult<()>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
    async fn move_to_column(&self, card_id: Id, column_id: Id, position: i32) -> RepoResult<()>;
    async fn search(&self, query: CardQuery) -> RepoResult<Vec<Card>>;
}

/// Repository for Label operations.
#[async_trait]
pub trait LabelRepository: Send + Sync {
    async fn create(&self, label: &Label) -> RepoResult<()>;
    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Label>>;
    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Label>>;
    async fn update(&self, label: &Label) -> RepoResult<()>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
    async fn attach_to_card(&self, card_id: Id, label_id: Id) -> RepoResult<()>;
    async fn detach_from_card(&self, card_id: Id, label_id: Id) -> RepoResult<()>;
    async fn get_for_card(&self, card_id: Id) -> RepoResult<Vec<Label>>;
}

/// Repository for Comment operations.
#[async_trait]
pub trait CommentRepository: Send + Sync {
    async fn create(&self, comment: &Comment) -> RepoResult<()>;
    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<Comment>>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
}

/// Repository for Activity log operations.
#[async_trait]
pub trait ActivityRepository: Send + Sync {
    async fn record(&self, activity: &Activity) -> RepoResult<()>;
    async fn list_by_card(&self, card_id: Id, limit: usize) -> RepoResult<Vec<Activity>>;
    async fn list_recent(&self, limit: usize) -> RepoResult<Vec<Activity>>;
}

/// Repository for Checklist operations.
#[async_trait]
pub trait ChecklistRepository: Send + Sync {
    async fn create(&self, item: &ChecklistItem) -> RepoResult<()>;
    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<ChecklistItem>>;
    async fn update(&self, item: &ChecklistItem) -> RepoResult<()>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
    async fn toggle(&self, id: Id) -> RepoResult<bool>;
}

/// Repository for Git reference operations.
#[async_trait]
pub trait GitReferenceRepository: Send + Sync {
    async fn create(&self, git_ref: &GitReference) -> RepoResult<()>;
    async fn get_by_id(&self, id: Id) -> RepoResult<Option<GitReference>>;
    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<GitReference>>;
    async fn find_by_commit(&self, commit_hash: &str) -> RepoResult<Vec<GitReference>>;
    async fn delete(&self, id: Id) -> RepoResult<()>;
}

/// Aggregate access to all repositories - Unit of Work pattern.
///
/// This trait provides a single point of access to all repositories
/// and supports transactional operations.
#[async_trait]
pub trait UnitOfWork: Send + Sync {
    fn boards(&self) -> &dyn BoardRepository;
    fn columns(&self) -> &dyn ColumnRepository;
    fn cards(&self) -> &dyn CardRepository;
    fn labels(&self) -> &dyn LabelRepository;
    fn comments(&self) -> &dyn CommentRepository;
    fn activities(&self) -> &dyn ActivityRepository;
    fn checklists(&self) -> &dyn ChecklistRepository;
    fn git_references(&self) -> &dyn GitReferenceRepository;
}
