//! Main event loop for the TUI.

use crate::app::App;
use crate::event::{handle_key, AsyncAction, EventResult};
use crate::ui::render;
use board_domain::UnitOfWork;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, stdout};
use std::sync::Arc;
use std::time::Duration;

/// Run the TUI application.
pub async fn run(uow: Arc<dyn UnitOfWork>) -> io::Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app and load boards
    let mut app = App::new(uow);
    if let Err(e) = app.load_boards().await {
        app.set_error(e);
    }

    // Main loop
    let result = run_loop(&mut terminal, &mut app).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

async fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    loop {
        // Render
        terminal.draw(|frame| render(frame, app))?;

        // Check for quit
        if app.should_quit {
            break;
        }

        // Check for auto-refresh
        if app.should_auto_refresh() {
            app.mark_refreshed();
            if let Err(e) = app.refresh_board().await {
                app.set_error(e);
            }
        }

        // Poll for events
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                // Only handle key press events (not release)
                if key.kind == KeyEventKind::Press {
                    match handle_key(app, key) {
                        EventResult::Continue => {}
                        EventResult::AsyncAction(action) => {
                            execute_async_action(app, action).await;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

async fn execute_async_action(app: &mut App, action: AsyncAction) {
    let result = match action {
        AsyncAction::LoadBoards => app.load_boards().await,
        AsyncAction::SelectBoard => app.select_board().await,
        AsyncAction::CreateCard => app.create_card().await,
        AsyncAction::SaveCard => app.save_card().await,
        AsyncAction::MoveCard(target) => app.move_card_to_column(target).await,
        AsyncAction::ConfirmAction => app.execute_confirmed_action().await,
        AsyncAction::RefreshBoard => app.refresh_board().await,
        AsyncAction::LoadCardComments => app.load_card_comments().await,
        AsyncAction::LoadCardActivities => app.load_card_activities().await,
        AsyncAction::LoadCardGitRefs => app.load_card_git_refs().await,
        AsyncAction::LoadCardChildren => app.load_card_children().await,
        AsyncAction::SubmitComment => app.submit_comment().await,
    };

    if let Err(e) = result {
        app.set_error(e);
    }
}
