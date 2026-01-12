//! Application state and logic for the TUI.

use board_app::{BoardService, BoardView, CardService, ColumnService, CreateCardCommand, GitService, UpdateCardCommand};
use board_domain::{Activity, Card, Column, Comment, GitReference, Id, Priority, UnitOfWork};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Application mode determines the current view/interaction state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Normal board navigation
    Normal,
    /// Viewing card details
    CardDetail,
    /// Creating a new card
    CreateCard,
    /// Editing an existing card
    EditCard,
    /// Selecting target column for move
    MoveCard,
    /// Selecting which board to view
    BoardSelect,
    /// Confirmation dialog
    Confirm,
    /// Full-screen card editor
    FullScreenCard,
    /// Adding a comment to a card
    AddComment,
}

/// Input field being edited in create mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputField {
    Title,
    Description,
    Priority,
}

/// Section of the full-screen card editor (legacy, kept for compatibility).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorSection {
    #[default]
    Description,
    Properties,
}

/// Tab in the full-screen card editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FullScreenTab {
    #[default]
    Description,
    Comments,
    History,
    GitRefs,
    Children,
}

/// Application state.
pub struct App {
    /// Current board data
    pub board_view: Option<BoardView>,
    /// Index of selected column
    pub selected_column: usize,
    /// Index of selected card within column
    pub selected_card: usize,
    /// Current application mode
    pub mode: AppMode,
    /// Previous mode (for returning from dialogs)
    pub previous_mode: AppMode,
    /// Input buffer for text entry
    pub input_buffer: String,
    /// Current input field in create mode
    pub input_field: InputField,
    /// Description buffer for card creation
    pub description_buffer: String,
    /// Priority selection for card creation
    pub priority_selection: Priority,
    /// Status/error message to display
    pub message: Option<String>,
    /// Whether the app should quit
    pub should_quit: bool,
    /// Confirmation action pending
    pub pending_action: Option<PendingAction>,
    /// Available boards for selection
    pub boards: Vec<board_domain::Board>,
    /// Selected board index in board select mode
    pub selected_board: usize,
    /// Target column index for move card mode
    pub target_column: usize,
    /// Card ID being edited
    pub editing_card_id: Option<Id>,
    /// Auto-refresh enabled
    pub auto_refresh: bool,
    /// Auto-refresh interval
    pub refresh_interval: Duration,
    /// Last refresh time
    pub last_refresh: Instant,
    /// Full-screen editor scroll offset
    pub fullscreen_scroll: usize,
    /// Full-screen editor active section (legacy)
    pub fullscreen_section: EditorSection,
    /// Full-screen editor active tab
    pub fullscreen_tab: FullScreenTab,
    /// Cached comments for current card
    pub card_comments: Vec<Comment>,
    /// Cached activities for current card
    pub card_activities: Vec<Activity>,
    /// Cached git refs for current card
    pub card_git_refs: Vec<GitReference>,
    /// Cached child cards for current card
    pub card_children: Vec<Card>,
    /// Buffer for comment input
    pub comment_buffer: String,

    // Services
    board_service: BoardService,
    card_service: CardService,
    #[allow(dead_code)]
    column_service: ColumnService,
    git_service: GitService,
}

/// Actions that need confirmation.
#[derive(Debug, Clone)]
pub enum PendingAction {
    DeleteCard(Id),
}

impl App {
    /// Create a new App instance with the given unit of work.
    pub fn new(uow: Arc<dyn UnitOfWork>) -> Self {
        Self {
            board_view: None,
            selected_column: 0,
            selected_card: 0,
            mode: AppMode::BoardSelect,
            previous_mode: AppMode::Normal,
            input_buffer: String::new(),
            input_field: InputField::Title,
            description_buffer: String::new(),
            priority_selection: Priority::Medium,
            message: None,
            should_quit: false,
            pending_action: None,
            boards: Vec::new(),
            selected_board: 0,
            target_column: 0,
            editing_card_id: None,
            auto_refresh: true,
            refresh_interval: Duration::from_secs(3),
            last_refresh: Instant::now(),
            fullscreen_scroll: 0,
            fullscreen_section: EditorSection::default(),
            fullscreen_tab: FullScreenTab::default(),
            card_comments: Vec::new(),
            card_activities: Vec::new(),
            card_git_refs: Vec::new(),
            card_children: Vec::new(),
            comment_buffer: String::new(),
            board_service: BoardService::new(uow.clone()),
            card_service: CardService::new(uow.clone()),
            column_service: ColumnService::new(uow.clone()),
            git_service: GitService::new(uow),
        }
    }

    /// Toggle auto-refresh on/off.
    pub fn toggle_auto_refresh(&mut self) {
        self.auto_refresh = !self.auto_refresh;
        self.message = Some(format!(
            "Auto-refresh: {}",
            if self.auto_refresh { "ON" } else { "OFF" }
        ));
    }

    /// Check if auto-refresh is due.
    pub fn should_auto_refresh(&self) -> bool {
        self.auto_refresh
            && self.mode == AppMode::Normal
            && self.last_refresh.elapsed() >= self.refresh_interval
    }

    /// Mark refresh as done.
    pub fn mark_refreshed(&mut self) {
        self.last_refresh = Instant::now();
    }

    /// Load a board by ID.
    pub async fn load_board(&mut self, board_id: Id) -> Result<(), String> {
        match self.board_service.get_board_full(board_id).await {
            Ok(Some(view)) => {
                self.board_view = Some(view);
                self.selected_column = 0;
                self.selected_card = 0;
                self.mode = AppMode::Normal;
                self.message = None;
                Ok(())
            }
            Ok(None) => Err(format!("Board not found: {}", board_id)),
            Err(e) => Err(format!("Failed to load board: {}", e)),
        }
    }

    /// Refresh the current board, preserving cursor position.
    pub async fn refresh_board(&mut self) -> Result<(), String> {
        if let Some(view) = &self.board_view {
            let board_id = view.board.id;
            let saved_column = self.selected_column;
            let saved_card = self.selected_card;

            self.load_board(board_id).await?;

            // Restore cursor position, clamping to valid range
            if let Some(view) = &self.board_view {
                self.selected_column = saved_column.min(view.columns.len().saturating_sub(1));
            }
            self.selected_card = saved_card;
            self.clamp_card_selection();
            Ok(())
        } else {
            Ok(())
        }
    }

    /// Load available boards list.
    pub async fn load_boards(&mut self) -> Result<(), String> {
        match self.board_service.list_boards().await {
            Ok(boards) => {
                self.boards = boards;
                self.selected_board = 0;
                Ok(())
            }
            Err(e) => Err(format!("Failed to load boards: {}", e)),
        }
    }

    /// Get cards in the currently selected column.
    pub fn cards_in_selected_column(&self) -> Vec<&Card> {
        let Some(view) = &self.board_view else {
            return Vec::new();
        };

        let Some(column) = view.columns.get(self.selected_column) else {
            return Vec::new();
        };

        view.cards
            .iter()
            .filter(|c| c.column_id == column.id)
            .collect()
    }

    /// Get the currently selected column.
    pub fn selected_column_data(&self) -> Option<&Column> {
        self.board_view
            .as_ref()
            .and_then(|v| v.columns.get(self.selected_column))
    }

    /// Get the currently selected card.
    pub fn selected_card_data(&self) -> Option<&Card> {
        let cards = self.cards_in_selected_column();
        cards.get(self.selected_card).copied()
    }

    /// Move selection left (previous column).
    pub fn move_left(&mut self) {
        if self.selected_column > 0 {
            self.selected_column -= 1;
            self.clamp_card_selection();
        }
    }

    /// Move selection right (next column).
    pub fn move_right(&mut self) {
        if let Some(view) = &self.board_view {
            if self.selected_column < view.columns.len().saturating_sub(1) {
                self.selected_column += 1;
                self.clamp_card_selection();
            }
        }
    }

    /// Move selection up (previous card).
    pub fn move_up(&mut self) {
        if self.selected_card > 0 {
            self.selected_card -= 1;
        }
    }

    /// Move selection down (next card).
    pub fn move_down(&mut self) {
        let cards = self.cards_in_selected_column();
        if self.selected_card < cards.len().saturating_sub(1) {
            self.selected_card += 1;
        }
    }

    /// Ensure card selection is within bounds.
    fn clamp_card_selection(&mut self) {
        let cards = self.cards_in_selected_column();
        if cards.is_empty() {
            self.selected_card = 0;
        } else if self.selected_card >= cards.len() {
            self.selected_card = cards.len() - 1;
        }
    }

    /// Enter card detail mode.
    pub fn enter_card_detail(&mut self) {
        if self.selected_card_data().is_some() {
            self.previous_mode = self.mode;
            self.mode = AppMode::CardDetail;
        }
    }

    /// Enter card creation mode.
    pub fn enter_create_card(&mut self) {
        self.previous_mode = self.mode;
        self.mode = AppMode::CreateCard;
        self.input_buffer.clear();
        self.description_buffer.clear();
        self.priority_selection = Priority::Medium;
        self.input_field = InputField::Title;
    }

    /// Enter card edit mode.
    pub fn enter_edit_card(&mut self) {
        let card_data = self.selected_card_data().map(|c| {
            (c.id, c.title.clone(), c.description.clone(), c.priority)
        });
        if let Some((id, title, description, priority)) = card_data {
            self.editing_card_id = Some(id);
            self.input_buffer = title;
            self.description_buffer = description.unwrap_or_default();
            self.priority_selection = priority;
            self.input_field = InputField::Title;
            self.previous_mode = self.mode;
            self.mode = AppMode::EditCard;
        }
    }

    /// Enter move card mode.
    pub fn enter_move_card(&mut self) {
        if self.selected_card_data().is_some() {
            self.previous_mode = self.mode;
            self.mode = AppMode::MoveCard;
            self.target_column = self.selected_column;
        }
    }

    /// Enter full-screen card editor mode.
    pub fn enter_full_screen_card(&mut self) {
        if self.selected_card_data().is_some() {
            self.previous_mode = self.mode;
            self.mode = AppMode::FullScreenCard;
            self.fullscreen_scroll = 0;
            self.fullscreen_section = EditorSection::Description;
            self.fullscreen_tab = FullScreenTab::Description;
        }
    }

    /// Scroll full-screen view up.
    pub fn fullscreen_scroll_up(&mut self) {
        self.fullscreen_scroll = self.fullscreen_scroll.saturating_sub(1);
    }

    /// Scroll full-screen view down.
    pub fn fullscreen_scroll_down(&mut self) {
        self.fullscreen_scroll = self.fullscreen_scroll.saturating_add(1);
    }

    /// Load comments for the selected card.
    pub async fn load_card_comments(&mut self) -> Result<(), String> {
        if let Some(card) = self.selected_card_data() {
            let card_id = card.id;
            match self.card_service.get_comments(card_id).await {
                Ok(comments) => {
                    self.card_comments = comments;
                    Ok(())
                }
                Err(e) => Err(format!("Failed to load comments: {}", e)),
            }
        } else {
            self.card_comments.clear();
            Ok(())
        }
    }

    /// Load activities for the selected card.
    pub async fn load_card_activities(&mut self) -> Result<(), String> {
        if let Some(card) = self.selected_card_data() {
            let card_id = card.id;
            match self.card_service.get_activities(card_id, 50).await {
                Ok(activities) => {
                    self.card_activities = activities;
                    Ok(())
                }
                Err(e) => Err(format!("Failed to load activities: {}", e)),
            }
        } else {
            self.card_activities.clear();
            Ok(())
        }
    }

    /// Load git refs for the selected card.
    pub async fn load_card_git_refs(&mut self) -> Result<(), String> {
        if let Some(card) = self.selected_card_data() {
            let card_id = card.id;
            match self.git_service.list_commits(card_id).await {
                Ok(refs) => {
                    self.card_git_refs = refs;
                    Ok(())
                }
                Err(e) => Err(format!("Failed to load git refs: {}", e)),
            }
        } else {
            self.card_git_refs.clear();
            Ok(())
        }
    }

    /// Load child cards for the selected card.
    pub async fn load_card_children(&mut self) -> Result<(), String> {
        if let Some(card) = self.selected_card_data() {
            let card_id = card.id;
            match self.card_service.list_children(card_id).await {
                Ok(children) => {
                    self.card_children = children;
                    Ok(())
                }
                Err(e) => Err(format!("Failed to load children: {}", e)),
            }
        } else {
            self.card_children.clear();
            Ok(())
        }
    }

    /// Enter add comment mode.
    pub fn enter_add_comment(&mut self) {
        if self.selected_card_data().is_some() {
            self.previous_mode = self.mode;
            self.mode = AppMode::AddComment;
            self.comment_buffer.clear();
        }
    }

    /// Submit the current comment.
    pub async fn submit_comment(&mut self) -> Result<(), String> {
        let content = self.comment_buffer.trim().to_string();
        if content.is_empty() {
            return Err("Comment cannot be empty".to_string());
        }

        let card_id = self
            .selected_card_data()
            .ok_or("No card selected")?
            .id;

        match self
            .card_service
            .add_comment(card_id, "tui".to_string(), content)
            .await
        {
            Ok(_) => {
                self.message = Some("Comment added".to_string());
                self.comment_buffer.clear();
                self.mode = AppMode::FullScreenCard;
                // Reload comments
                self.load_card_comments().await?;
                Ok(())
            }
            Err(e) => Err(format!("Failed to add comment: {}", e)),
        }
    }

    /// Move target column left.
    pub fn target_left(&mut self) {
        if self.target_column > 0 {
            self.target_column -= 1;
        }
    }

    /// Move target column right.
    pub fn target_right(&mut self) {
        if let Some(view) = &self.board_view {
            if self.target_column < view.columns.len().saturating_sub(1) {
                self.target_column += 1;
            }
        }
    }

    /// Request card deletion (with confirmation).
    pub fn request_delete_card(&mut self) {
        if let Some(card) = self.selected_card_data() {
            self.pending_action = Some(PendingAction::DeleteCard(card.id));
            self.previous_mode = self.mode;
            self.mode = AppMode::Confirm;
        }
    }

    /// Return to previous mode.
    pub fn go_back(&mut self) {
        self.mode = self.previous_mode;
        self.pending_action = None;
    }

    /// Create a new card with current input.
    pub async fn create_card(&mut self) -> Result<(), String> {
        let title = self.input_buffer.trim().to_string();
        if title.is_empty() {
            return Err("Title cannot be empty".to_string());
        }

        let column = self
            .selected_column_data()
            .ok_or("No column selected")?;
        let column_id = column.id;

        let cmd = CreateCardCommand {
            column_id,
            title,
            description: if self.description_buffer.is_empty() {
                None
            } else {
                Some(self.description_buffer.clone())
            },
            priority: Some(self.priority_selection),
            card_type: None,
            parent_id: None,
            assignee: None,
            actor: "tui".to_string(),
        };

        match self.card_service.create_card(cmd).await {
            Ok(card) => {
                self.message = Some(format!("Created card: {}", card.title));
                self.input_buffer.clear();
                self.description_buffer.clear();
                self.mode = AppMode::Normal;
                self.refresh_board().await?;
                Ok(())
            }
            Err(e) => Err(format!("Failed to create card: {}", e)),
        }
    }

    /// Save edits to the current card.
    pub async fn save_card(&mut self) -> Result<(), String> {
        let card_id = self.editing_card_id.ok_or("No card being edited")?;
        let title = self.input_buffer.trim().to_string();
        if title.is_empty() {
            return Err("Title cannot be empty".to_string());
        }

        let cmd = UpdateCardCommand {
            title: Some(title.clone()),
            description: Some(if self.description_buffer.is_empty() {
                None
            } else {
                Some(self.description_buffer.clone())
            }),
            priority: Some(self.priority_selection),
            ..Default::default()
        };

        match self.card_service.update_card(card_id, cmd, "tui".to_string()).await {
            Ok(_) => {
                self.message = Some(format!("Updated card: {}", title));
                self.editing_card_id = None;
                self.input_buffer.clear();
                self.description_buffer.clear();
                self.mode = AppMode::Normal;
                self.refresh_board().await?;
                Ok(())
            }
            Err(e) => Err(format!("Failed to update card: {}", e)),
        }
    }

    /// Move the selected card to the target column.
    pub async fn move_card_to_column(&mut self, target_column_idx: usize) -> Result<(), String> {
        let card = self
            .selected_card_data()
            .ok_or("No card selected")?;
        let card_id = card.id;

        let view = self.board_view.as_ref().ok_or("No board loaded")?;
        let target_column = view
            .columns
            .get(target_column_idx)
            .ok_or("Invalid column")?;
        let target_column_id = target_column.id;

        match self
            .card_service
            .move_card(card_id, target_column_id, 0, "tui".to_string())
            .await
        {
            Ok(()) => {
                self.message = Some("Card moved".to_string());
                self.mode = AppMode::Normal;
                self.selected_column = target_column_idx;
                self.refresh_board().await?;
                Ok(())
            }
            Err(e) => Err(format!("Failed to move card: {}", e)),
        }
    }

    /// Execute the pending confirmed action.
    pub async fn execute_confirmed_action(&mut self) -> Result<(), String> {
        let action = self.pending_action.take();
        match action {
            Some(PendingAction::DeleteCard(card_id)) => {
                match self.card_service.delete_card(card_id).await {
                    Ok(()) => {
                        self.message = Some("Card deleted".to_string());
                        self.mode = AppMode::Normal;
                        self.refresh_board().await?;
                        Ok(())
                    }
                    Err(e) => Err(format!("Failed to delete card: {}", e)),
                }
            }
            None => {
                self.mode = AppMode::Normal;
                Ok(())
            }
        }
    }

    /// Cycle priority selection forward.
    pub fn cycle_priority(&mut self) {
        self.priority_selection = match self.priority_selection {
            Priority::Low => Priority::Medium,
            Priority::Medium => Priority::High,
            Priority::High => Priority::Critical,
            Priority::Critical => Priority::Low,
        };
    }

    /// Move to next input field in create mode.
    pub fn next_input_field(&mut self) {
        self.input_field = match self.input_field {
            InputField::Title => InputField::Description,
            InputField::Description => InputField::Priority,
            InputField::Priority => InputField::Title,
        };
    }

    /// Move board selection up.
    pub fn board_select_up(&mut self) {
        if self.selected_board > 0 {
            self.selected_board -= 1;
        }
    }

    /// Move board selection down.
    pub fn board_select_down(&mut self) {
        if self.selected_board < self.boards.len().saturating_sub(1) {
            self.selected_board += 1;
        }
    }

    /// Select the currently highlighted board.
    pub async fn select_board(&mut self) -> Result<(), String> {
        if let Some(board) = self.boards.get(self.selected_board) {
            let board_id = board.id;
            self.load_board(board_id).await
        } else {
            Err("No board selected".to_string())
        }
    }

    /// Set an error message.
    pub fn set_error(&mut self, msg: String) {
        self.message = Some(msg);
    }

    /// Clear the current message.
    pub fn clear_message(&mut self) {
        self.message = None;
    }
}
