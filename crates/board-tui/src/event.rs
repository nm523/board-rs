//! Keyboard event handling.

use crate::app::{App, AppMode, FullScreenTab, InputField};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Result of handling an event.
pub enum EventResult {
    /// Continue running
    Continue,
    /// Need to run an async action
    AsyncAction(AsyncAction),
}

/// Async actions to be executed by the run loop.
pub enum AsyncAction {
    LoadBoards,
    SelectBoard,
    CreateCard,
    SaveCard,
    MoveCard(usize),
    ConfirmAction,
    RefreshBoard,
    LoadCardComments,
    LoadCardActivities,
    LoadCardGitRefs,
    LoadCardChildren,
    SubmitComment,
}

/// Handle a key event based on current mode.
pub fn handle_key(app: &mut App, key: KeyEvent) -> EventResult {
    // Global quit on Ctrl+C
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return EventResult::Continue;
    }

    match app.mode {
        AppMode::Normal => handle_normal_mode(app, key),
        AppMode::CardDetail => handle_card_detail_mode(app, key),
        AppMode::CreateCard => handle_create_card_mode(app, key),
        AppMode::EditCard => handle_edit_card_mode(app, key),
        AppMode::MoveCard => handle_move_card_mode(app, key),
        AppMode::BoardSelect => handle_board_select_mode(app, key),
        AppMode::Confirm => handle_confirm_mode(app, key),
        AppMode::FullScreenCard => handle_full_screen_card_mode(app, key),
        AppMode::AddComment => handle_add_comment_mode(app, key),
    }
}

fn handle_normal_mode(app: &mut App, key: KeyEvent) -> EventResult {
    app.clear_message();

    match key.code {
        // Quit
        KeyCode::Char('q') => {
            app.should_quit = true;
        }

        // Navigation
        KeyCode::Char('h') | KeyCode::Left => app.move_left(),
        KeyCode::Char('j') | KeyCode::Down => app.move_down(),
        KeyCode::Char('k') | KeyCode::Up => app.move_up(),
        KeyCode::Char('l') | KeyCode::Right => app.move_right(),

        // Actions
        KeyCode::Enter => app.enter_card_detail(),
        KeyCode::Char('f') => app.enter_full_screen_card(),
        KeyCode::Char('n') => app.enter_create_card(),
        KeyCode::Char('m') => app.enter_move_card(),
        KeyCode::Char('d') => app.request_delete_card(),

        // Board selection
        KeyCode::Char('b') => {
            app.mode = AppMode::BoardSelect;
            return EventResult::AsyncAction(AsyncAction::LoadBoards);
        }

        // Refresh
        KeyCode::Char('r') => {
            return EventResult::AsyncAction(AsyncAction::RefreshBoard);
        }

        // Toggle auto-refresh
        KeyCode::Char('a') => {
            app.toggle_auto_refresh();
        }

        _ => {}
    }

    EventResult::Continue
}

fn handle_card_detail_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => app.go_back(),
        KeyCode::Char('e') => app.enter_edit_card(),
        KeyCode::Char('f') => app.enter_full_screen_card(),
        _ => {}
    }
    EventResult::Continue
}

fn handle_edit_card_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Esc => {
            app.editing_card_id = None;
            app.go_back();
        }
        KeyCode::Tab => {
            app.next_input_field();
        }
        KeyCode::Enter => {
            return EventResult::AsyncAction(AsyncAction::SaveCard);
        }
        KeyCode::Char(' ') if app.input_field == InputField::Priority => {
            app.cycle_priority();
        }
        KeyCode::Char(c) => match app.input_field {
            InputField::Title => app.input_buffer.push(c),
            InputField::Description => app.description_buffer.push(c),
            InputField::Priority => {}
        },
        KeyCode::Backspace => match app.input_field {
            InputField::Title => {
                app.input_buffer.pop();
            }
            InputField::Description => {
                app.description_buffer.pop();
            }
            InputField::Priority => {}
        },
        _ => {}
    }
    EventResult::Continue
}

fn handle_create_card_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Esc => {
            app.go_back();
        }
        KeyCode::Tab => {
            app.next_input_field();
        }
        KeyCode::Enter => {
            return EventResult::AsyncAction(AsyncAction::CreateCard);
        }
        KeyCode::Char(' ') if app.input_field == InputField::Priority => {
            app.cycle_priority();
        }
        KeyCode::Char(c) => match app.input_field {
            InputField::Title => app.input_buffer.push(c),
            InputField::Description => app.description_buffer.push(c),
            InputField::Priority => {}
        },
        KeyCode::Backspace => match app.input_field {
            InputField::Title => {
                app.input_buffer.pop();
            }
            InputField::Description => {
                app.description_buffer.pop();
            }
            InputField::Priority => {}
        },
        _ => {}
    }
    EventResult::Continue
}

fn handle_move_card_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Esc => {
            app.go_back();
        }
        KeyCode::Char('h') | KeyCode::Left => app.target_left(),
        KeyCode::Char('l') | KeyCode::Right => app.target_right(),
        KeyCode::Enter => {
            let target = app.target_column;
            return EventResult::AsyncAction(AsyncAction::MoveCard(target));
        }
        _ => {}
    }
    EventResult::Continue
}

fn handle_board_select_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => {
            if app.board_view.is_some() {
                app.mode = AppMode::Normal;
            } else {
                app.should_quit = true;
            }
        }
        KeyCode::Char('j') | KeyCode::Down => app.board_select_down(),
        KeyCode::Char('k') | KeyCode::Up => app.board_select_up(),
        KeyCode::Enter => {
            return EventResult::AsyncAction(AsyncAction::SelectBoard);
        }
        _ => {}
    }
    EventResult::Continue
}

fn handle_confirm_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            return EventResult::AsyncAction(AsyncAction::ConfirmAction);
        }
        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
            app.go_back();
        }
        _ => {}
    }
    EventResult::Continue
}

fn handle_full_screen_card_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        // Exit
        KeyCode::Char('q') | KeyCode::Esc => {
            app.mode = AppMode::Normal;
        }

        // Tab switching
        KeyCode::Char('d') => {
            app.fullscreen_tab = FullScreenTab::Description;
            app.fullscreen_scroll = 0;
        }
        KeyCode::Char('c') => {
            app.fullscreen_tab = FullScreenTab::Comments;
            app.fullscreen_scroll = 0;
            return EventResult::AsyncAction(AsyncAction::LoadCardComments);
        }
        KeyCode::Char('h') => {
            app.fullscreen_tab = FullScreenTab::History;
            app.fullscreen_scroll = 0;
            return EventResult::AsyncAction(AsyncAction::LoadCardActivities);
        }
        KeyCode::Char('g') => {
            app.fullscreen_tab = FullScreenTab::GitRefs;
            app.fullscreen_scroll = 0;
            return EventResult::AsyncAction(AsyncAction::LoadCardGitRefs);
        }
        KeyCode::Char('s') => {
            app.fullscreen_tab = FullScreenTab::Children;
            app.fullscreen_scroll = 0;
            return EventResult::AsyncAction(AsyncAction::LoadCardChildren);
        }

        // Scroll
        KeyCode::Char('j') | KeyCode::Down => app.fullscreen_scroll_down(),
        KeyCode::Char('k') | KeyCode::Up => app.fullscreen_scroll_up(),

        // Actions
        KeyCode::Char('e') => app.enter_edit_card(),
        KeyCode::Char('m') => app.enter_move_card(),
        KeyCode::Char('a') if app.fullscreen_tab == FullScreenTab::Comments => {
            app.enter_add_comment();
        }

        _ => {}
    }
    EventResult::Continue
}

fn handle_add_comment_mode(app: &mut App, key: KeyEvent) -> EventResult {
    match key.code {
        KeyCode::Esc => {
            app.comment_buffer.clear();
            app.mode = AppMode::FullScreenCard;
        }
        KeyCode::Enter => {
            return EventResult::AsyncAction(AsyncAction::SubmitComment);
        }
        KeyCode::Char(c) => {
            app.comment_buffer.push(c);
        }
        KeyCode::Backspace => {
            app.comment_buffer.pop();
        }
        _ => {}
    }
    EventResult::Continue
}
