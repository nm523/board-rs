//! Core domain entities for the Kanban board.
//!
//! These types are pure domain objects with no external dependencies
//! beyond basic utilities (uuid, chrono, serde).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique identifier for all entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Id(Uuid);

impl Id {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }
}

impl Default for Id {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for Id {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

/// A Kanban board containing columns and cards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub id: Id,
    pub name: String,
    pub description: Option<String>,
    pub workflow_type: WorkflowType,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Board {
    pub fn new(name: impl Into<String>, description: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Id::new(),
            name: name.into(),
            description,
            workflow_type: WorkflowType::default(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_workflow_type(mut self, workflow_type: WorkflowType) -> Self {
        self.workflow_type = workflow_type;
        self
    }
}

/// A column (lane) within a board.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    pub id: Id,
    pub board_id: Id,
    pub name: String,
    pub position: i32,
    pub wip_limit: Option<u32>,
    pub created_at: DateTime<Utc>,
}

impl Column {
    pub fn new(board_id: Id, name: impl Into<String>, position: i32) -> Self {
        Self {
            id: Id::new(),
            board_id,
            name: name.into(),
            position,
            wip_limit: None,
            created_at: Utc::now(),
        }
    }
}

/// Priority levels for cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    #[default]
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for Priority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Priority::Low => write!(f, "low"),
            Priority::Medium => write!(f, "medium"),
            Priority::High => write!(f, "high"),
            Priority::Critical => write!(f, "critical"),
        }
    }
}

impl std::str::FromStr for Priority {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "low" => Ok(Priority::Low),
            "medium" => Ok(Priority::Medium),
            "high" => Ok(Priority::High),
            "critical" => Ok(Priority::Critical),
            _ => Err(format!("unknown priority: {}", s)),
        }
    }
}

/// Status of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CardStatus {
    #[default]
    Active,
    Blocked,
    Completed,
    Archived,
}

impl std::fmt::Display for CardStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CardStatus::Active => write!(f, "active"),
            CardStatus::Blocked => write!(f, "blocked"),
            CardStatus::Completed => write!(f, "completed"),
            CardStatus::Archived => write!(f, "archived"),
        }
    }
}

impl std::str::FromStr for CardStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "active" => Ok(CardStatus::Active),
            "blocked" => Ok(CardStatus::Blocked),
            "completed" => Ok(CardStatus::Completed),
            "archived" => Ok(CardStatus::Archived),
            _ => Err(format!("unknown status: {}", s)),
        }
    }
}

/// Type of card for hierarchy support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CardType {
    Epic,
    Feature,
    Story,
    #[default]
    Task,
    Bug,
}

impl CardType {
    /// Returns a short display character for the card type.
    pub fn short(&self) -> char {
        match self {
            CardType::Epic => 'E',
            CardType::Feature => 'F',
            CardType::Story => 'S',
            CardType::Task => 'T',
            CardType::Bug => 'B',
        }
    }
}

impl std::fmt::Display for CardType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CardType::Epic => write!(f, "epic"),
            CardType::Feature => write!(f, "feature"),
            CardType::Story => write!(f, "story"),
            CardType::Task => write!(f, "task"),
            CardType::Bug => write!(f, "bug"),
        }
    }
}

impl std::str::FromStr for CardType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "epic" | "e" => Ok(CardType::Epic),
            "feature" | "f" => Ok(CardType::Feature),
            "story" | "s" => Ok(CardType::Story),
            "task" | "t" => Ok(CardType::Task),
            "bug" | "b" => Ok(CardType::Bug),
            _ => Err(format!("unknown card type: {}", s)),
        }
    }
}

/// Workflow type for a board, controlling card movement rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WorkflowType {
    /// Cards can only move to adjacent columns (position ±1).
    /// This prevents skipping workflow steps (e.g., To Do → Done).
    #[default]
    Sequential,
    /// Cards can move to any column freely.
    Free,
}

impl std::fmt::Display for WorkflowType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkflowType::Sequential => write!(f, "sequential"),
            WorkflowType::Free => write!(f, "free"),
        }
    }
}

impl std::str::FromStr for WorkflowType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sequential" => Ok(WorkflowType::Sequential),
            "free" => Ok(WorkflowType::Free),
            _ => Err(format!("unknown workflow type: {} (expected 'sequential' or 'free')", s)),
        }
    }
}

/// A card (work item) on the board.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: Id,
    pub column_id: Id,
    pub short_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub position: i32,
    pub priority: Priority,
    pub status: CardStatus,
    pub card_type: CardType,
    pub parent_id: Option<Id>,
    pub assignee: Option<String>,
    pub due_date: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Card {
    pub fn new(column_id: Id, title: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Id::new(),
            column_id,
            short_id: 0, // Set by service layer
            title: title.into(),
            description: None,
            position: 0,
            priority: Priority::default(),
            status: CardStatus::default(),
            card_type: CardType::default(),
            parent_id: None,
            assignee: None,
            due_date: None,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_short_id(mut self, short_id: i32) -> Self {
        self.short_id = short_id;
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_card_type(mut self, card_type: CardType) -> Self {
        self.card_type = card_type;
        self
    }

    pub fn with_parent(mut self, parent_id: Id) -> Self {
        self.parent_id = Some(parent_id);
        self
    }

    pub fn with_assignee(mut self, assignee: impl Into<String>) -> Self {
        self.assignee = Some(assignee.into());
        self
    }
}

/// Labels for categorizing cards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Label {
    pub id: Id,
    pub board_id: Id,
    pub name: String,
    pub color: String,
}

impl Label {
    pub fn new(board_id: Id, name: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            id: Id::new(),
            board_id,
            name: name.into(),
            color: color.into(),
        }
    }
}

/// A comment on a card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: Id,
    pub card_id: Id,
    pub author: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

impl Comment {
    pub fn new(card_id: Id, author: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: Id::new(),
            card_id,
            author: author.into(),
            content: content.into(),
            created_at: Utc::now(),
        }
    }
}

/// Types of activity that can occur on a card.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActivityAction {
    Created,
    Updated,
    Moved {
        from_column: Id,
        to_column: Id,
    },
    Commented,
    LabelAdded {
        label_id: Id,
    },
    LabelRemoved {
        label_id: Id,
    },
    AssigneeChanged {
        old_assignee: Option<String>,
        new_assignee: Option<String>,
    },
    StatusChanged {
        old_status: CardStatus,
        new_status: CardStatus,
    },
    GitCommitLinked {
        commit_hash: String,
        branch_name: Option<String>,
    },
    GitCommitUnlinked {
        commit_hash: String,
    },
}

/// Activity log entry for a card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity {
    pub id: Id,
    pub card_id: Id,
    pub actor: String,
    pub action: ActivityAction,
    pub created_at: DateTime<Utc>,
}

impl Activity {
    pub fn new(card_id: Id, actor: impl Into<String>, action: ActivityAction) -> Self {
        Self {
            id: Id::new(),
            card_id,
            actor: actor.into(),
            action,
            created_at: Utc::now(),
        }
    }
}

/// A checklist item within a card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: Id,
    pub card_id: Id,
    pub content: String,
    pub completed: bool,
    pub position: i32,
}

impl ChecklistItem {
    pub fn new(card_id: Id, content: impl Into<String>, position: i32) -> Self {
        Self {
            id: Id::new(),
            card_id,
            content: content.into(),
            completed: false,
            position,
        }
    }
}

/// A reference to a git commit linked to a card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitReference {
    pub id: Id,
    pub card_id: Id,
    pub commit_hash: String,
    pub short_hash: String,
    pub branch_name: Option<String>,
    pub commit_message: Option<String>,
    pub author: Option<String>,
    pub commit_date: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl GitReference {
    pub fn new(
        card_id: Id,
        commit_hash: impl Into<String>,
        branch_name: Option<String>,
    ) -> Self {
        let hash = commit_hash.into();
        let short = hash.chars().take(7).collect();
        Self {
            id: Id::new(),
            card_id,
            commit_hash: hash,
            short_hash: short,
            branch_name,
            commit_message: None,
            author: None,
            commit_date: None,
            created_at: Utc::now(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.commit_message = Some(message.into());
        self
    }

    pub fn with_author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    pub fn with_commit_date(mut self, date: DateTime<Utc>) -> Self {
        self.commit_date = Some(date);
        self
    }
}
