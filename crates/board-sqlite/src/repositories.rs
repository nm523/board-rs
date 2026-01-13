//! SQLite repository implementations.

use async_trait::async_trait;
use board_domain::{
    Activity, ActivityAction, ActivityRepository, Board, BoardRepository, Card, CardQuery,
    CardRepository, ChecklistItem, ChecklistRepository, Column, ColumnRepository, Comment,
    CommentRepository, GitReference, GitReferenceRepository, Id, Label, LabelRepository,
    RepoError, RepoResult, UnitOfWork,
};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

/// SQLite-backed Unit of Work implementation.
pub struct SqliteUnitOfWork {
    #[allow(dead_code)] // Will be used for transaction support
    pool: SqlitePool,
    boards: SqliteBoardRepository,
    columns: SqliteColumnRepository,
    cards: SqliteCardRepository,
    labels: SqliteLabelRepository,
    comments: SqliteCommentRepository,
    activities: SqliteActivityRepository,
    checklists: SqliteChecklistRepository,
    git_references: SqliteGitReferenceRepository,
}

impl SqliteUnitOfWork {
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            boards: SqliteBoardRepository::new(pool.clone()),
            columns: SqliteColumnRepository::new(pool.clone()),
            cards: SqliteCardRepository::new(pool.clone()),
            labels: SqliteLabelRepository::new(pool.clone()),
            comments: SqliteCommentRepository::new(pool.clone()),
            activities: SqliteActivityRepository::new(pool.clone()),
            checklists: SqliteChecklistRepository::new(pool.clone()),
            git_references: SqliteGitReferenceRepository::new(pool.clone()),
            pool,
        }
    }
}

impl UnitOfWork for SqliteUnitOfWork {
    fn boards(&self) -> &dyn BoardRepository {
        &self.boards
    }

    fn columns(&self) -> &dyn ColumnRepository {
        &self.columns
    }

    fn cards(&self) -> &dyn CardRepository {
        &self.cards
    }

    fn labels(&self) -> &dyn LabelRepository {
        &self.labels
    }

    fn comments(&self) -> &dyn CommentRepository {
        &self.comments
    }

    fn activities(&self) -> &dyn ActivityRepository {
        &self.activities
    }

    fn checklists(&self) -> &dyn ChecklistRepository {
        &self.checklists
    }

    fn git_references(&self) -> &dyn GitReferenceRepository {
        &self.git_references
    }
}

// ============================================================================
// Board Repository
// ============================================================================

#[derive(FromRow)]
struct BoardRow {
    id: String,
    name: String,
    description: Option<String>,
    workflow_type: String,
    created_at: String,
    updated_at: String,
}

impl TryFrom<BoardRow> for Board {
    type Error = RepoError;

    fn try_from(row: BoardRow) -> Result<Self, Self::Error> {
        Ok(Board {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            name: row.name,
            description: row.description,
            workflow_type: row.workflow_type.parse().map_err(|e: String| RepoError::Internal(e))?,
            created_at: parse_datetime(&row.created_at)?,
            updated_at: parse_datetime(&row.updated_at)?,
        })
    }
}

pub struct SqliteBoardRepository {
    pool: SqlitePool,
}

impl SqliteBoardRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BoardRepository for SqliteBoardRepository {
    async fn create(&self, board: &Board) -> RepoResult<()> {
        sqlx::query(
            "INSERT INTO boards (id, name, description, workflow_type, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(board.id.to_string())
        .bind(&board.name)
        .bind(&board.description)
        .bind(board.workflow_type.to_string())
        .bind(board.created_at.to_rfc3339())
        .bind(board.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Board>> {
        let row: Option<BoardRow> = sqlx::query_as("SELECT * FROM boards WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(Board::try_from).transpose()
    }

    async fn list_all(&self) -> RepoResult<Vec<Board>> {
        let rows: Vec<BoardRow> = sqlx::query_as("SELECT * FROM boards ORDER BY created_at DESC")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Board::try_from).collect()
    }

    async fn update(&self, board: &Board) -> RepoResult<()> {
        sqlx::query("UPDATE boards SET name = ?, description = ?, workflow_type = ?, updated_at = ? WHERE id = ?")
            .bind(&board.name)
            .bind(&board.description)
            .bind(board.workflow_type.to_string())
            .bind(board.updated_at.to_rfc3339())
            .bind(board.id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM boards WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }
}

// ============================================================================
// Column Repository
// ============================================================================

#[derive(FromRow)]
struct ColumnRow {
    id: String,
    board_id: String,
    name: String,
    position: i32,
    wip_limit: Option<i32>,
    created_at: String,
}

impl TryFrom<ColumnRow> for Column {
    type Error = RepoError;

    fn try_from(row: ColumnRow) -> Result<Self, Self::Error> {
        Ok(Column {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            board_id: row.board_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            name: row.name,
            position: row.position,
            wip_limit: row.wip_limit.map(|l| l as u32),
            created_at: parse_datetime(&row.created_at)?,
        })
    }
}

pub struct SqliteColumnRepository {
    pool: SqlitePool,
}

impl SqliteColumnRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ColumnRepository for SqliteColumnRepository {
    async fn create(&self, column: &Column) -> RepoResult<()> {
        sqlx::query(
            "INSERT INTO columns (id, board_id, name, position, wip_limit, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(column.id.to_string())
        .bind(column.board_id.to_string())
        .bind(&column.name)
        .bind(column.position)
        .bind(column.wip_limit.map(|l| l as i32))
        .bind(column.created_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Column>> {
        let row: Option<ColumnRow> = sqlx::query_as("SELECT * FROM columns WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(Column::try_from).transpose()
    }

    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Column>> {
        let rows: Vec<ColumnRow> =
            sqlx::query_as("SELECT * FROM columns WHERE board_id = ? ORDER BY position")
                .bind(board_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Column::try_from).collect()
    }

    async fn update(&self, column: &Column) -> RepoResult<()> {
        sqlx::query("UPDATE columns SET name = ?, position = ?, wip_limit = ? WHERE id = ?")
            .bind(&column.name)
            .bind(column.position)
            .bind(column.wip_limit.map(|l| l as i32))
            .bind(column.id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM columns WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn reorder(&self, board_id: Id, column_ids: &[Id]) -> RepoResult<()> {
        for (pos, id) in column_ids.iter().enumerate() {
            sqlx::query("UPDATE columns SET position = ? WHERE id = ? AND board_id = ?")
                .bind(pos as i32)
                .bind(id.to_string())
                .bind(board_id.to_string())
                .execute(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;
        }
        Ok(())
    }
}

// ============================================================================
// Card Repository
// ============================================================================

#[derive(FromRow)]
struct CardRow {
    id: String,
    column_id: String,
    short_id: Option<i32>,
    title: String,
    description: Option<String>,
    position: i32,
    priority: String,
    status: String,
    card_type: String,
    parent_id: Option<String>,
    assignee: Option<String>,
    due_date: Option<String>,
    created_at: String,
    updated_at: String,
}

impl TryFrom<CardRow> for Card {
    type Error = RepoError;

    fn try_from(row: CardRow) -> Result<Self, Self::Error> {
        Ok(Card {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            column_id: row.column_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            short_id: row.short_id.unwrap_or(0),
            title: row.title,
            description: row.description,
            position: row.position,
            priority: row.priority.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            status: row.status.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            card_type: row.card_type.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            parent_id: row.parent_id.map(|p| p.parse()).transpose().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            assignee: row.assignee,
            due_date: row.due_date.as_ref().map(|d| parse_datetime(d)).transpose()?,
            created_at: parse_datetime(&row.created_at)?,
            updated_at: parse_datetime(&row.updated_at)?,
        })
    }
}

pub struct SqliteCardRepository {
    pool: SqlitePool,
}

impl SqliteCardRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CardRepository for SqliteCardRepository {
    async fn create(&self, card: &Card) -> RepoResult<()> {
        sqlx::query(
            r#"INSERT INTO cards
               (id, column_id, short_id, title, description, position, priority, status, card_type, parent_id, assignee, due_date, created_at, updated_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(card.id.to_string())
        .bind(card.column_id.to_string())
        .bind(card.short_id)
        .bind(&card.title)
        .bind(&card.description)
        .bind(card.position)
        .bind(card.priority.to_string())
        .bind(card.status.to_string())
        .bind(card.card_type.to_string())
        .bind(card.parent_id.map(|p| p.to_string()))
        .bind(&card.assignee)
        .bind(card.due_date.map(|d| d.to_rfc3339()))
        .bind(card.created_at.to_rfc3339())
        .bind(card.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Card>> {
        let row: Option<CardRow> = sqlx::query_as("SELECT * FROM cards WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(Card::try_from).transpose()
    }

    async fn get_by_short_id(&self, board_id: Id, short_id: i32) -> RepoResult<Option<Card>> {
        let row: Option<CardRow> = sqlx::query_as(
            r#"SELECT cards.* FROM cards
               INNER JOIN columns ON cards.column_id = columns.id
               WHERE columns.board_id = ? AND cards.short_id = ?"#,
        )
        .bind(board_id.to_string())
        .bind(short_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(Card::try_from).transpose()
    }

    async fn get_next_short_id(&self, board_id: Id) -> RepoResult<i32> {
        let result: (i32,) = sqlx::query_as(
            r#"SELECT COALESCE(MAX(cards.short_id), 0) + 1 FROM cards
               INNER JOIN columns ON cards.column_id = columns.id
               WHERE columns.board_id = ?"#,
        )
        .bind(board_id.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(result.0)
    }

    async fn list_by_column(&self, column_id: Id) -> RepoResult<Vec<Card>> {
        let rows: Vec<CardRow> =
            sqlx::query_as("SELECT * FROM cards WHERE column_id = ? ORDER BY position")
                .bind(column_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Card::try_from).collect()
    }

    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Card>> {
        let rows: Vec<CardRow> = sqlx::query_as(
            r#"SELECT cards.* FROM cards
               INNER JOIN columns ON cards.column_id = columns.id
               WHERE columns.board_id = ?
               ORDER BY columns.position, cards.position"#,
        )
        .bind(board_id.to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Card::try_from).collect()
    }

    async fn update(&self, card: &Card) -> RepoResult<()> {
        sqlx::query(
            r#"UPDATE cards SET
               column_id = ?, title = ?, description = ?, position = ?,
               priority = ?, status = ?, card_type = ?, parent_id = ?,
               assignee = ?, due_date = ?, updated_at = ?
               WHERE id = ?"#,
        )
        .bind(card.column_id.to_string())
        .bind(&card.title)
        .bind(&card.description)
        .bind(card.position)
        .bind(card.priority.to_string())
        .bind(card.status.to_string())
        .bind(card.card_type.to_string())
        .bind(card.parent_id.map(|p| p.to_string()))
        .bind(&card.assignee)
        .bind(card.due_date.map(|d| d.to_rfc3339()))
        .bind(card.updated_at.to_rfc3339())
        .bind(card.id.to_string())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM cards WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn move_to_column(&self, card_id: Id, column_id: Id, position: i32) -> RepoResult<()> {
        sqlx::query("UPDATE cards SET column_id = ?, position = ?, updated_at = ? WHERE id = ?")
            .bind(column_id.to_string())
            .bind(position)
            .bind(Utc::now().to_rfc3339())
            .bind(card_id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn search(&self, query: CardQuery) -> RepoResult<Vec<Card>> {
        let mut sql = String::from(
            r#"SELECT cards.* FROM cards
               INNER JOIN columns ON cards.column_id = columns.id
               WHERE 1=1"#,
        );
        let mut bindings: Vec<String> = Vec::new();

        if let Some(board_id) = query.board_id {
            sql.push_str(" AND columns.board_id = ?");
            bindings.push(board_id.to_string());
        }
        if let Some(column_id) = query.column_id {
            sql.push_str(" AND cards.column_id = ?");
            bindings.push(column_id.to_string());
        }
        if let Some(ref assignee) = query.assignee {
            sql.push_str(" AND cards.assignee = ?");
            bindings.push(assignee.clone());
        }
        if let Some(status) = query.status {
            sql.push_str(" AND cards.status = ?");
            bindings.push(status.to_string());
        }
        if let Some(priority) = query.priority {
            sql.push_str(" AND cards.priority = ?");
            bindings.push(priority.to_string());
        }
        if let Some(ref text) = query.text_search {
            sql.push_str(" AND (cards.title LIKE ? OR cards.description LIKE ?)");
            let pattern = format!("%{}%", text);
            bindings.push(pattern.clone());
            bindings.push(pattern);
        }

        sql.push_str(" ORDER BY columns.position, cards.position");

        let mut query_builder = sqlx::query_as::<_, CardRow>(&sql);
        for binding in bindings {
            query_builder = query_builder.bind(binding);
        }

        let rows: Vec<CardRow> = query_builder
            .fetch_all(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Card::try_from).collect()
    }
}

// ============================================================================
// Label Repository
// ============================================================================

#[derive(FromRow)]
struct LabelRow {
    id: String,
    board_id: String,
    name: String,
    color: String,
}

impl TryFrom<LabelRow> for Label {
    type Error = RepoError;

    fn try_from(row: LabelRow) -> Result<Self, Self::Error> {
        Ok(Label {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            board_id: row.board_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            name: row.name,
            color: row.color,
        })
    }
}

pub struct SqliteLabelRepository {
    pool: SqlitePool,
}

impl SqliteLabelRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl LabelRepository for SqliteLabelRepository {
    async fn create(&self, label: &Label) -> RepoResult<()> {
        sqlx::query("INSERT INTO labels (id, board_id, name, color) VALUES (?, ?, ?, ?)")
            .bind(label.id.to_string())
            .bind(label.board_id.to_string())
            .bind(&label.name)
            .bind(&label.color)
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_by_id(&self, id: Id) -> RepoResult<Option<Label>> {
        let row: Option<LabelRow> = sqlx::query_as("SELECT * FROM labels WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(Label::try_from).transpose()
    }

    async fn list_by_board(&self, board_id: Id) -> RepoResult<Vec<Label>> {
        let rows: Vec<LabelRow> =
            sqlx::query_as("SELECT * FROM labels WHERE board_id = ? ORDER BY name")
                .bind(board_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Label::try_from).collect()
    }

    async fn update(&self, label: &Label) -> RepoResult<()> {
        sqlx::query("UPDATE labels SET name = ?, color = ? WHERE id = ?")
            .bind(&label.name)
            .bind(&label.color)
            .bind(label.id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM labels WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn attach_to_card(&self, card_id: Id, label_id: Id) -> RepoResult<()> {
        sqlx::query("INSERT OR IGNORE INTO card_labels (card_id, label_id) VALUES (?, ?)")
            .bind(card_id.to_string())
            .bind(label_id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn detach_from_card(&self, card_id: Id, label_id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM card_labels WHERE card_id = ? AND label_id = ?")
            .bind(card_id.to_string())
            .bind(label_id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_for_card(&self, card_id: Id) -> RepoResult<Vec<Label>> {
        let rows: Vec<LabelRow> = sqlx::query_as(
            r#"SELECT labels.* FROM labels
               INNER JOIN card_labels ON labels.id = card_labels.label_id
               WHERE card_labels.card_id = ?"#,
        )
        .bind(card_id.to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Label::try_from).collect()
    }
}

// ============================================================================
// Comment Repository
// ============================================================================

#[derive(FromRow)]
struct CommentRow {
    id: String,
    card_id: String,
    author: String,
    content: String,
    created_at: String,
}

impl TryFrom<CommentRow> for Comment {
    type Error = RepoError;

    fn try_from(row: CommentRow) -> Result<Self, Self::Error> {
        Ok(Comment {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            card_id: row.card_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            author: row.author,
            content: row.content,
            created_at: parse_datetime(&row.created_at)?,
        })
    }
}

pub struct SqliteCommentRepository {
    pool: SqlitePool,
}

impl SqliteCommentRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CommentRepository for SqliteCommentRepository {
    async fn create(&self, comment: &Comment) -> RepoResult<()> {
        sqlx::query(
            "INSERT INTO comments (id, card_id, author, content, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(comment.id.to_string())
        .bind(comment.card_id.to_string())
        .bind(&comment.author)
        .bind(&comment.content)
        .bind(comment.created_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<Comment>> {
        let rows: Vec<CommentRow> =
            sqlx::query_as("SELECT * FROM comments WHERE card_id = ? ORDER BY created_at")
                .bind(card_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Comment::try_from).collect()
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM comments WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }
}

// ============================================================================
// Activity Repository
// ============================================================================

#[derive(FromRow)]
struct ActivityRow {
    id: String,
    card_id: String,
    actor: String,
    action: String,
    created_at: String,
}

impl TryFrom<ActivityRow> for Activity {
    type Error = RepoError;

    fn try_from(row: ActivityRow) -> Result<Self, Self::Error> {
        let action: ActivityAction = serde_json::from_str(&row.action)
            .map_err(|e| RepoError::Internal(format!("failed to parse action: {}", e)))?;

        Ok(Activity {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            card_id: row.card_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            actor: row.actor,
            action,
            created_at: parse_datetime(&row.created_at)?,
        })
    }
}

pub struct SqliteActivityRepository {
    pool: SqlitePool,
}

impl SqliteActivityRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ActivityRepository for SqliteActivityRepository {
    async fn record(&self, activity: &Activity) -> RepoResult<()> {
        let action_json = serde_json::to_string(&activity.action)
            .map_err(|e| RepoError::Internal(format!("failed to serialize action: {}", e)))?;

        sqlx::query(
            "INSERT INTO activities (id, card_id, actor, action, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(activity.id.to_string())
        .bind(activity.card_id.to_string())
        .bind(&activity.actor)
        .bind(action_json)
        .bind(activity.created_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn list_by_card(&self, card_id: Id, limit: usize) -> RepoResult<Vec<Activity>> {
        let rows: Vec<ActivityRow> = sqlx::query_as(
            "SELECT * FROM activities WHERE card_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(card_id.to_string())
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Activity::try_from).collect()
    }

    async fn list_recent(&self, limit: usize) -> RepoResult<Vec<Activity>> {
        let rows: Vec<ActivityRow> =
            sqlx::query_as("SELECT * FROM activities ORDER BY created_at DESC LIMIT ?")
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(Activity::try_from).collect()
    }
}

// ============================================================================
// Checklist Repository
// ============================================================================

#[derive(FromRow)]
struct ChecklistItemRow {
    id: String,
    card_id: String,
    content: String,
    completed: i32,
    position: i32,
}

impl TryFrom<ChecklistItemRow> for ChecklistItem {
    type Error = RepoError;

    fn try_from(row: ChecklistItemRow) -> Result<Self, Self::Error> {
        Ok(ChecklistItem {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            card_id: row.card_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            content: row.content,
            completed: row.completed != 0,
            position: row.position,
        })
    }
}

pub struct SqliteChecklistRepository {
    pool: SqlitePool,
}

impl SqliteChecklistRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ChecklistRepository for SqliteChecklistRepository {
    async fn create(&self, item: &ChecklistItem) -> RepoResult<()> {
        sqlx::query(
            "INSERT INTO checklist_items (id, card_id, content, completed, position) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(item.id.to_string())
        .bind(item.card_id.to_string())
        .bind(&item.content)
        .bind(item.completed as i32)
        .bind(item.position)
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<ChecklistItem>> {
        let rows: Vec<ChecklistItemRow> =
            sqlx::query_as("SELECT * FROM checklist_items WHERE card_id = ? ORDER BY position")
                .bind(card_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(ChecklistItem::try_from).collect()
    }

    async fn update(&self, item: &ChecklistItem) -> RepoResult<()> {
        sqlx::query(
            "UPDATE checklist_items SET content = ?, completed = ?, position = ? WHERE id = ?",
        )
        .bind(&item.content)
        .bind(item.completed as i32)
        .bind(item.position)
        .bind(item.id.to_string())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM checklist_items WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn toggle(&self, id: Id) -> RepoResult<bool> {
        let row: Option<ChecklistItemRow> =
            sqlx::query_as("SELECT * FROM checklist_items WHERE id = ?")
                .bind(id.to_string())
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        let item = row.ok_or_else(|| RepoError::NotFound(format!("checklist item {}", id)))?;
        let new_state = item.completed == 0;

        sqlx::query("UPDATE checklist_items SET completed = ? WHERE id = ?")
            .bind(new_state as i32)
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(new_state)
    }
}

// ============================================================================
// Git Reference Repository
// ============================================================================

#[derive(FromRow)]
struct GitReferenceRow {
    id: String,
    card_id: String,
    commit_hash: String,
    short_hash: String,
    branch_name: Option<String>,
    commit_message: Option<String>,
    author: Option<String>,
    commit_date: Option<String>,
    created_at: String,
}

impl TryFrom<GitReferenceRow> for GitReference {
    type Error = RepoError;

    fn try_from(row: GitReferenceRow) -> Result<Self, Self::Error> {
        let commit_date = row
            .commit_date
            .map(|s| parse_datetime(&s))
            .transpose()?;

        Ok(GitReference {
            id: row.id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            card_id: row.card_id.parse().map_err(|e| RepoError::Internal(format!("{}", e)))?,
            commit_hash: row.commit_hash,
            short_hash: row.short_hash,
            branch_name: row.branch_name,
            commit_message: row.commit_message,
            author: row.author,
            commit_date,
            created_at: parse_datetime(&row.created_at)?,
        })
    }
}

pub struct SqliteGitReferenceRepository {
    pool: SqlitePool,
}

impl SqliteGitReferenceRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl GitReferenceRepository for SqliteGitReferenceRepository {
    async fn create(&self, git_ref: &GitReference) -> RepoResult<()> {
        sqlx::query(
            "INSERT INTO git_references (id, card_id, commit_hash, short_hash, branch_name, commit_message, author, commit_date, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(git_ref.id.to_string())
        .bind(git_ref.card_id.to_string())
        .bind(&git_ref.commit_hash)
        .bind(&git_ref.short_hash)
        .bind(&git_ref.branch_name)
        .bind(&git_ref.commit_message)
        .bind(&git_ref.author)
        .bind(git_ref.commit_date.map(|d| d.to_rfc3339()))
        .bind(git_ref.created_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }

    async fn get_by_id(&self, id: Id) -> RepoResult<Option<GitReference>> {
        let row: Option<GitReferenceRow> =
            sqlx::query_as("SELECT * FROM git_references WHERE id = ?")
                .bind(id.to_string())
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        row.map(GitReference::try_from).transpose()
    }

    async fn list_by_card(&self, card_id: Id) -> RepoResult<Vec<GitReference>> {
        let rows: Vec<GitReferenceRow> =
            sqlx::query_as("SELECT * FROM git_references WHERE card_id = ? ORDER BY created_at DESC")
                .bind(card_id.to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(GitReference::try_from).collect()
    }

    async fn find_by_commit(&self, commit_hash: &str) -> RepoResult<Vec<GitReference>> {
        let rows: Vec<GitReferenceRow> =
            sqlx::query_as("SELECT * FROM git_references WHERE commit_hash = ? OR commit_hash LIKE ?")
                .bind(commit_hash)
                .bind(format!("{}%", commit_hash))
                .fetch_all(&self.pool)
                .await
                .map_err(|e| RepoError::Database(e.to_string()))?;

        rows.into_iter().map(GitReference::try_from).collect()
    }

    async fn delete(&self, id: Id) -> RepoResult<()> {
        sqlx::query("DELETE FROM git_references WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| RepoError::Database(e.to_string()))?;

        Ok(())
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

fn parse_datetime(s: &str) -> Result<DateTime<Utc>, RepoError> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| RepoError::Internal(format!("failed to parse datetime '{}': {}", s, e)))
}
