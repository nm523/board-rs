//! MCP server implementation for board-rs.

use board_app::{BoardService, CardService, ColumnService, CreateCardCommand, GitService};
use board_domain::{CardStatus, CardType, Id, Priority, UnitOfWork, WorkflowType};
use rmcp::{
    handler::server::{tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Content, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// MCP server for the Kanban board.
#[derive(Clone)]
pub struct BoardMcpServer {
    board_service: Arc<BoardService>,
    card_service: Arc<CardService>,
    column_service: Arc<ColumnService>,
    git_service: Arc<GitService>,
    tool_router: ToolRouter<Self>,
}

impl BoardMcpServer {
    /// Create a new MCP server with the given unit of work.
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self {
            board_service: Arc::new(BoardService::new(uow.clone())),
            card_service: Arc::new(CardService::new(uow.clone())),
            column_service: Arc::new(ColumnService::new(uow.clone())),
            git_service: Arc::new(GitService::new(uow)),
            tool_router: Self::tool_router(),
        }
    }
}

// ============================================================================
// Request types for tools
// ============================================================================

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateBoardRequest {
    /// Name of the board
    pub name: String,
    /// Optional description
    pub description: Option<String>,
    /// Workflow type: "sequential" (adjacent moves only) or "free" (any move). Defaults to "sequential".
    pub workflow_type: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetBoardRequest {
    /// Board ID (UUID format)
    pub board_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateCardRequest {
    /// Column ID to place the card in
    pub column_id: String,
    /// Card title/summary
    pub title: String,
    /// Detailed description (markdown supported)
    pub description: Option<String>,
    /// Priority: low, medium, high, critical
    pub priority: Option<String>,
    /// Card type: epic, feature, story, task, bug
    pub card_type: Option<String>,
    /// Parent card ID for hierarchy
    pub parent_id: Option<String>,
    /// Assignee identifier
    pub assignee: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateCardRequest {
    /// Card ID to update
    pub card_id: String,
    /// New title (optional)
    pub title: Option<String>,
    /// New description (optional)
    pub description: Option<String>,
    /// New priority: low, medium, high, critical (optional)
    pub priority: Option<String>,
    /// New status: active, blocked, completed, archived (optional)
    pub status: Option<String>,
    /// New card type: epic, feature, story, task, bug (optional)
    pub card_type: Option<String>,
    /// New parent card ID (optional, use empty string to clear parent)
    pub parent_id: Option<String>,
    /// New assignee (optional, use empty string to unassign)
    pub assignee: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveCardRequest {
    /// Card ID to move
    pub card_id: String,
    /// Target column ID
    pub to_column_id: String,
    /// Position in column (0 = top)
    pub position: Option<i32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetCardRequest {
    /// Card ID
    pub card_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddCommentRequest {
    /// Card ID
    pub card_id: String,
    /// Comment content
    pub content: String,
    /// Author identifier (defaults to "mcp-agent")
    pub author: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListCardsRequest {
    /// Board ID to list cards from
    pub board_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListColumnsRequest {
    /// Board ID
    pub board_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LinkGitCommitRequest {
    /// Card ID to link the commit to
    pub card_id: String,
    /// Full git commit hash
    pub commit_hash: String,
    /// Branch name (optional)
    pub branch_name: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListGitCommitsRequest {
    /// Card ID to list commits for
    pub card_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UnlinkGitCommitRequest {
    /// Git reference ID to unlink
    pub ref_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindByCommitRequest {
    /// Commit hash (full or partial) to search for
    pub commit_hash: String,
}

// ============================================================================
// Response types for structured output
// ============================================================================

#[derive(Debug, Serialize)]
struct BoardSummary {
    id: String,
    name: String,
    description: Option<String>,
    workflow_type: String,
}

#[derive(Debug, Serialize)]
struct ColumnSummary {
    id: String,
    name: String,
    position: i32,
}

#[derive(Debug, Serialize)]
struct CardSummary {
    id: String,
    short_id: i32,
    title: String,
    column_id: String,
    card_type: String,
    priority: String,
    status: String,
    parent_id: Option<String>,
    assignee: Option<String>,
}

#[derive(Debug, Serialize)]
struct BoardFullView {
    board: BoardSummary,
    columns: Vec<ColumnSummary>,
    cards: Vec<CardSummary>,
}

#[derive(Debug, Serialize)]
struct GitRefSummary {
    id: String,
    card_id: String,
    commit_hash: String,
    short_hash: String,
    branch_name: Option<String>,
    created_at: String,
}

// ============================================================================
// Tool implementations
// ============================================================================

#[tool_router]
impl BoardMcpServer {
    #[tool(description = "List all available kanban boards")]
    async fn list_boards(&self) -> Result<CallToolResult, McpError> {
        let boards = self
            .board_service
            .list_boards()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summaries: Vec<BoardSummary> = boards
            .into_iter()
            .map(|b| BoardSummary {
                id: b.id.to_string(),
                name: b.name,
                description: b.description,
                workflow_type: b.workflow_type.to_string(),
            })
            .collect();

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "Create a new kanban board with default columns (Backlog, To Do, In Progress, Review, Done)")]
    async fn create_board(
        &self,
        Parameters(req): Parameters<CreateBoardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let workflow_type = req
            .workflow_type
            .as_ref()
            .map(|w| w.parse::<WorkflowType>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid workflow_type: {}", e), None))?;

        let board = self
            .board_service
            .create_board(req.name, req.description, workflow_type)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summary = BoardSummary {
            id: board.id.to_string(),
            name: board.name,
            description: board.description,
            workflow_type: board.workflow_type.to_string(),
        };

        let json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Created board:\n{}",
            json
        ))]))
    }

    #[tool(description = "Get complete board state including all columns and cards")]
    async fn get_board(
        &self,
        Parameters(req): Parameters<GetBoardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let board_id: Id = req
            .board_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid board_id: {}", e), None))?;

        let view = self
            .board_service
            .get_board_full(board_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .ok_or_else(|| McpError::invalid_params("Board not found", None))?;

        let full_view = BoardFullView {
            board: BoardSummary {
                id: view.board.id.to_string(),
                name: view.board.name,
                description: view.board.description,
                workflow_type: view.board.workflow_type.to_string(),
            },
            columns: view
                .columns
                .into_iter()
                .map(|c| ColumnSummary {
                    id: c.id.to_string(),
                    name: c.name,
                    position: c.position,
                })
                .collect(),
            cards: view
                .cards
                .into_iter()
                .map(|c| CardSummary {
                    id: c.id.to_string(),
                    short_id: c.short_id,
                    title: c.title,
                    column_id: c.column_id.to_string(),
                    card_type: c.card_type.to_string(),
                    priority: c.priority.to_string(),
                    status: c.status.to_string(),
                    parent_id: c.parent_id.map(|id| id.to_string()),
                    assignee: c.assignee,
                })
                .collect(),
        };

        let json = serde_json::to_string_pretty(&full_view)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "List columns for a board")]
    async fn list_columns(
        &self,
        Parameters(req): Parameters<ListColumnsRequest>,
    ) -> Result<CallToolResult, McpError> {
        let board_id: Id = req
            .board_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid board_id: {}", e), None))?;

        let columns = self
            .column_service
            .list_by_board(board_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summaries: Vec<ColumnSummary> = columns
            .into_iter()
            .map(|c| ColumnSummary {
                id: c.id.to_string(),
                name: c.name,
                position: c.position,
            })
            .collect();

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "Create a new card/task on the board")]
    async fn create_card(
        &self,
        Parameters(req): Parameters<CreateCardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let column_id: Id = req
            .column_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid column_id: {}", e), None))?;

        let priority = req
            .priority
            .as_ref()
            .map(|p| p.parse::<Priority>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid priority: {}", e), None))?;

        let card_type = req
            .card_type
            .as_ref()
            .map(|t| t.parse::<CardType>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_type: {}", e), None))?;

        let parent_id = req
            .parent_id
            .as_ref()
            .map(|p| p.parse::<Id>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid parent_id: {}", e), None))?;

        let cmd = CreateCardCommand {
            column_id,
            title: req.title.clone(),
            description: req.description,
            priority,
            card_type,
            parent_id,
            assignee: req.assignee,
            actor: "mcp-agent".to_string(),
        };

        let card = self
            .card_service
            .create_card(cmd)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summary = CardSummary {
            id: card.id.to_string(),
            short_id: card.short_id,
            title: card.title,
            column_id: card.column_id.to_string(),
            card_type: card.card_type.to_string(),
            priority: card.priority.to_string(),
            status: card.status.to_string(),
            parent_id: card.parent_id.map(|id| id.to_string()),
            assignee: card.assignee,
        };

        let json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Created card:\n{}",
            json
        ))]))
    }

    #[tool(description = "Get details of a specific card")]
    async fn get_card(
        &self,
        Parameters(req): Parameters<GetCardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let card = self
            .card_service
            .get_card(card_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .ok_or_else(|| McpError::invalid_params("Card not found", None))?;

        #[derive(Serialize)]
        struct CardDetail {
            id: String,
            short_id: i32,
            title: String,
            description: Option<String>,
            column_id: String,
            card_type: String,
            priority: String,
            status: String,
            parent_id: Option<String>,
            assignee: Option<String>,
            created_at: String,
            updated_at: String,
        }

        let detail = CardDetail {
            id: card.id.to_string(),
            short_id: card.short_id,
            title: card.title,
            description: card.description,
            column_id: card.column_id.to_string(),
            card_type: card.card_type.to_string(),
            priority: card.priority.to_string(),
            status: card.status.to_string(),
            parent_id: card.parent_id.map(|id| id.to_string()),
            assignee: card.assignee,
            created_at: card.created_at.to_rfc3339(),
            updated_at: card.updated_at.to_rfc3339(),
        };

        let json = serde_json::to_string_pretty(&detail)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "Update a card's title, description, priority, status, or assignee")]
    async fn update_card(
        &self,
        Parameters(req): Parameters<UpdateCardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let priority = req
            .priority
            .as_ref()
            .map(|p| p.parse::<Priority>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid priority: {}", e), None))?;

        let status = req
            .status
            .as_ref()
            .map(|s| s.parse::<CardStatus>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid status: {}", e), None))?;

        let card_type = req
            .card_type
            .as_ref()
            .map(|t| t.parse::<CardType>())
            .transpose()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_type: {}", e), None))?;

        // Handle parent_id: Some("") means clear parent, Some(value) means set parent, None means no change
        let parent_id = req.parent_id.map(|p| {
            if p.is_empty() {
                None
            } else {
                Some(p.parse::<Id>().map_err(|e| {
                    McpError::invalid_params(format!("Invalid parent_id: {}", e), None)
                }))
            }
        });
        // Flatten Result<Option<Id>, McpError> to Option<Option<Id>>
        let parent_id = match parent_id {
            None => None,
            Some(None) => Some(None),
            Some(Some(Ok(id))) => Some(Some(id)),
            Some(Some(Err(e))) => return Err(e),
        };

        // Handle assignee: Some("") means unassign, Some(value) means assign, None means no change
        let assignee = req.assignee.map(|a| if a.is_empty() { None } else { Some(a) });

        let cmd = board_app::UpdateCardCommand {
            title: req.title,
            description: req.description.map(Some),
            priority,
            status,
            card_type,
            parent_id,
            assignee,
        };

        let card = self
            .card_service
            .update_card(card_id, cmd, "mcp-agent".to_string())
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summary = CardSummary {
            id: card.id.to_string(),
            short_id: card.short_id,
            title: card.title,
            column_id: card.column_id.to_string(),
            card_type: card.card_type.to_string(),
            priority: card.priority.to_string(),
            status: card.status.to_string(),
            parent_id: card.parent_id.map(|id| id.to_string()),
            assignee: card.assignee,
        };

        let json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Updated card:\n{}",
            json
        ))]))
    }

    #[tool(description = "Move a card to a different column")]
    async fn move_card(
        &self,
        Parameters(req): Parameters<MoveCardRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let to_column_id: Id = req
            .to_column_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid to_column_id: {}", e), None))?;

        self.card_service
            .move_card(
                card_id,
                to_column_id,
                req.position.unwrap_or(0),
                "mcp-agent".to_string(),
            )
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Moved card {} to column {}",
            card_id, to_column_id
        ))]))
    }

    #[tool(description = "List all cards on a board")]
    async fn list_cards(
        &self,
        Parameters(req): Parameters<ListCardsRequest>,
    ) -> Result<CallToolResult, McpError> {
        let board_id: Id = req
            .board_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid board_id: {}", e), None))?;

        let cards = self
            .card_service
            .list_by_board(board_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summaries: Vec<CardSummary> = cards
            .into_iter()
            .map(|c| CardSummary {
                id: c.id.to_string(),
                short_id: c.short_id,
                title: c.title,
                column_id: c.column_id.to_string(),
                card_type: c.card_type.to_string(),
                priority: c.priority.to_string(),
                status: c.status.to_string(),
                parent_id: c.parent_id.map(|id| id.to_string()),
                assignee: c.assignee,
            })
            .collect();

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "Add a comment to a card")]
    async fn add_comment(
        &self,
        Parameters(req): Parameters<AddCommentRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let author = req.author.unwrap_or_else(|| "mcp-agent".to_string());

        let comment = self
            .card_service
            .add_comment(card_id, author.clone(), req.content.clone())
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        #[derive(Serialize)]
        struct CommentSummary {
            id: String,
            card_id: String,
            author: String,
            content: String,
            created_at: String,
        }

        let summary = CommentSummary {
            id: comment.id.to_string(),
            card_id: comment.card_id.to_string(),
            author: comment.author,
            content: comment.content,
            created_at: comment.created_at.to_rfc3339(),
        };

        let json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Added comment:\n{}",
            json
        ))]))
    }

    #[tool(description = "Link a git commit to a card for tracking development work")]
    async fn link_git_commit(
        &self,
        Parameters(req): Parameters<LinkGitCommitRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let git_ref = self
            .git_service
            .link_commit(
                card_id,
                req.commit_hash,
                req.branch_name,
                "mcp-agent".to_string(),
            )
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summary = GitRefSummary {
            id: git_ref.id.to_string(),
            card_id: git_ref.card_id.to_string(),
            commit_hash: git_ref.commit_hash,
            short_hash: git_ref.short_hash,
            branch_name: git_ref.branch_name,
            created_at: git_ref.created_at.to_rfc3339(),
        };

        let json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Linked git commit:\n{}",
            json
        ))]))
    }

    #[tool(description = "List all git commits linked to a card")]
    async fn list_git_commits(
        &self,
        Parameters(req): Parameters<ListGitCommitsRequest>,
    ) -> Result<CallToolResult, McpError> {
        let card_id: Id = req
            .card_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid card_id: {}", e), None))?;

        let refs = self
            .git_service
            .list_commits(card_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summaries: Vec<GitRefSummary> = refs
            .into_iter()
            .map(|r| GitRefSummary {
                id: r.id.to_string(),
                card_id: r.card_id.to_string(),
                commit_hash: r.commit_hash,
                short_hash: r.short_hash,
                branch_name: r.branch_name,
                created_at: r.created_at.to_rfc3339(),
            })
            .collect();

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(description = "Unlink a git commit from a card")]
    async fn unlink_git_commit(
        &self,
        Parameters(req): Parameters<UnlinkGitCommitRequest>,
    ) -> Result<CallToolResult, McpError> {
        let ref_id: Id = req
            .ref_id
            .parse()
            .map_err(|e| McpError::invalid_params(format!("Invalid ref_id: {}", e), None))?;

        self.git_service
            .unlink_commit(ref_id, "mcp-agent".to_string())
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Unlinked git reference: {}",
            ref_id
        ))]))
    }

    #[tool(description = "Find cards linked to a specific git commit")]
    async fn find_cards_by_commit(
        &self,
        Parameters(req): Parameters<FindByCommitRequest>,
    ) -> Result<CallToolResult, McpError> {
        let refs = self
            .git_service
            .find_by_commit(&req.commit_hash)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let summaries: Vec<GitRefSummary> = refs
            .into_iter()
            .map(|r| GitRefSummary {
                id: r.id.to_string(),
                card_id: r.card_id.to_string(),
                commit_hash: r.commit_hash,
                short_hash: r.short_hash,
                branch_name: r.branch_name,
                created_at: r.created_at.to_rfc3339(),
            })
            .collect();

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![Content::text(json)]))
    }
}

// ============================================================================
// ServerHandler implementation
// ============================================================================

#[tool_handler]
impl ServerHandler for BoardMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Kanban board server for planning and tracking work items. \
                 Use list_boards to see available boards, get_board to view \
                 a board's columns and cards, create_card to add new work items, \
                 and move_card to transition cards between columns."
                    .to_string(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}
