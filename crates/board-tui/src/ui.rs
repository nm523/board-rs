//! UI rendering functions using ratatui.

use crate::app::{App, AppMode, FullScreenTab, InputField};
use board_domain::{Activity, ActivityAction, CardStatus, Comment, GitReference, Priority};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

/// Main render function.
pub fn render(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Min(0),    // Main content
            Constraint::Length(3), // Footer
        ])
        .split(frame.area());

    render_header(frame, app, chunks[0]);

    match app.mode {
        AppMode::BoardSelect => render_board_select(frame, app, chunks[1]),
        AppMode::FullScreenCard => render_full_screen_card(frame, app, chunks[1]),
        _ => render_board(frame, app, chunks[1]),
    }

    render_footer(frame, app, chunks[2]);

    // Render overlays
    match app.mode {
        AppMode::CardDetail => render_card_detail(frame, app),
        AppMode::CreateCard => render_card_form(frame, app, " New Card "),
        AppMode::EditCard => render_card_form(frame, app, " Edit Card "),
        AppMode::MoveCard => render_move_card(frame, app),
        AppMode::Confirm => render_confirm(frame, app),
        AppMode::AddComment => render_add_comment(frame, app),
        _ => {}
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let title = match &app.board_view {
        Some(view) => format!(" {} ", view.board.name),
        None => " board-rs ".to_string(),
    };

    let mode_str = match app.mode {
        AppMode::Normal => "NORMAL",
        AppMode::CardDetail => "DETAIL",
        AppMode::CreateCard => "CREATE",
        AppMode::EditCard => "EDIT",
        AppMode::MoveCard => "MOVE",
        AppMode::BoardSelect => "SELECT BOARD",
        AppMode::Confirm => "CONFIRM",
        AppMode::FullScreenCard => "FULL SCREEN",
        AppMode::AddComment => "ADD COMMENT",
    };

    let auto_refresh_indicator = if app.auto_refresh {
        Span::styled(" [auto]", Style::default().fg(Color::Green))
    } else {
        Span::styled(" [manual]", Style::default().fg(Color::DarkGray))
    };

    let header = Paragraph::new(Line::from(vec![
        Span::styled(title, Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" | "),
        Span::styled(mode_str, Style::default().fg(Color::Yellow)),
        auto_refresh_indicator,
    ]))
    .block(Block::default().borders(Borders::ALL));

    frame.render_widget(header, area);
}

fn render_board(frame: &mut Frame, app: &App, area: Rect) {
    let Some(view) = &app.board_view else {
        let empty = Paragraph::new("No board loaded. Press 'b' to select a board.")
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(empty, area);
        return;
    };

    if view.columns.is_empty() {
        let empty = Paragraph::new("No columns in this board.")
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(empty, area);
        return;
    }

    // Create equal-width columns
    let column_constraints: Vec<Constraint> = view
        .columns
        .iter()
        .map(|_| Constraint::Ratio(1, view.columns.len() as u32))
        .collect();

    let column_areas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(column_constraints)
        .split(area);

    for (idx, column) in view.columns.iter().enumerate() {
        let is_selected_column = idx == app.selected_column;

        // Get cards for this column
        let cards_in_column: Vec<_> = view
            .cards
            .iter()
            .filter(|c| c.column_id == column.id)
            .collect();

        let items: Vec<ListItem> = cards_in_column
            .iter()
            .enumerate()
            .map(|(card_idx, card)| {
                let is_selected = is_selected_column && card_idx == app.selected_card;

                // Short ID prefix
                let short_id_text = if card.short_id > 0 {
                    format!("#{:<3} ", card.short_id)
                } else {
                    "     ".to_string()
                };
                let short_id_style = Style::default().fg(Color::DarkGray);

                // Card type indicator
                let type_indicator = format!("[{}] ", card.card_type.short());
                let type_style = Style::default().fg(Color::Cyan);

                // Priority indicator
                let priority_indicator = match card.priority {
                    Priority::Critical => Span::styled("!!! ", Style::default().fg(Color::Red)),
                    Priority::High => Span::styled("!!  ", Style::default().fg(Color::Yellow)),
                    Priority::Medium => Span::styled("!   ", Style::default().fg(Color::Blue)),
                    Priority::Low => Span::styled("    ", Style::default().fg(Color::Gray)),
                };

                let title_style = if is_selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };

                // Adjust title width for new prefixes: #NNN [T] !!! title
                let prefix_len = 5 + 4 + 4; // "#NNN " + "[T] " + "!!! "
                let available_width = column_areas[idx].width as usize;
                let title_width = available_width.saturating_sub(prefix_len);
                let title = truncate(&card.title, title_width);

                ListItem::new(Line::from(vec![
                    Span::styled(short_id_text, short_id_style),
                    Span::styled(type_indicator, type_style),
                    priority_indicator,
                    Span::styled(title, title_style),
                ]))
            })
            .collect();

        let column_style = if is_selected_column {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default()
        };

        let column_title = format!(" {} ({}) ", column.name, cards_in_column.len());
        let list = List::new(items).block(
            Block::default()
                .title(column_title)
                .borders(Borders::ALL)
                .border_style(column_style),
        );

        frame.render_widget(list, column_areas[idx]);
    }
}

fn render_board_select(frame: &mut Frame, app: &App, area: Rect) {
    if app.boards.is_empty() {
        let empty = Paragraph::new("No boards found. Create one using the CLI:\n\n  board board create <name>")
            .block(Block::default().title(" Select Board ").borders(Borders::ALL));
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = app
        .boards
        .iter()
        .enumerate()
        .map(|(idx, board)| {
            let style = if idx == app.selected_board {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(Span::styled(&board.name, style)))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(" Select Board ")
            .borders(Borders::ALL),
    );

    frame.render_widget(list, area);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let help_text = match app.mode {
        AppMode::Normal => "hjkl: navigate | Enter: details | f: full view | n: new | m: move | d: delete | q: quit",
        AppMode::CardDetail => "e: edit | f: full view | q/Esc: back",
        AppMode::CreateCard => "Tab: next field | Enter: create | Esc: cancel",
        AppMode::EditCard => "Tab: next field | Enter: save | Esc: cancel",
        AppMode::MoveCard => "h/l: select column | Enter: move | Esc: cancel",
        AppMode::BoardSelect => "j/k: select | Enter: open | q: quit",
        AppMode::Confirm => "y: confirm | n/Esc: cancel",
        AppMode::FullScreenCard => "d/c/h/g/s: tabs | j/k: scroll | a: comment | e: edit | m: move | q/Esc: back",
        AppMode::AddComment => "Enter: submit | Esc: cancel",
    };

    let message = app.message.as_deref().unwrap_or(help_text);
    let style = if app.message.is_some() {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Gray)
    };

    let footer = Paragraph::new(message)
        .style(style)
        .block(Block::default().borders(Borders::ALL));

    frame.render_widget(footer, area);
}

fn render_card_detail(frame: &mut Frame, app: &App) {
    let Some(card) = app.selected_card_data() else {
        return;
    };

    let area = centered_rect(60, 60, frame.area());
    frame.render_widget(Clear, area);

    // Card header with short_id and type
    let card_header = if card.short_id > 0 {
        format!("#{} [{}]", card.short_id, card.card_type.short())
    } else {
        format!("[{}]", card.card_type.short())
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(card_header, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" "),
            Span::raw(&card.title),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Priority: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(
                card.priority.to_string(),
                Style::default().fg(priority_color(card.priority)),
            ),
        ]),
        Line::from(vec![
            Span::styled("Status: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(card.status.to_string()),
        ]),
    ];

    if let Some(assignee) = &card.assignee {
        lines.push(Line::from(vec![
            Span::styled("Assignee: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(assignee),
        ]));
    }

    lines.push(Line::from(""));

    if let Some(desc) = &card.description {
        lines.push(Line::from(Span::styled(
            "Description:",
            Style::default().add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(desc.as_str()));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("Created: ", Style::default().fg(Color::Gray)),
        Span::raw(card.created_at.format("%Y-%m-%d %H:%M").to_string()),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Updated: ", Style::default().fg(Color::Gray)),
        Span::raw(card.updated_at.format("%Y-%m-%d %H:%M").to_string()),
    ]));

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(" Card Details ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        );

    frame.render_widget(paragraph, area);
}

fn render_card_form(frame: &mut Frame, app: &App, title: &str) {
    let area = centered_rect(50, 40, frame.area());
    frame.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Title
            Constraint::Length(3), // Description
            Constraint::Length(3), // Priority
            Constraint::Min(0),    // Spacer
        ])
        .split(area);

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));
    frame.render_widget(block, area);

    // Title input
    let title_style = if app.input_field == InputField::Title {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let title_input = Paragraph::new(app.input_buffer.as_str())
        .block(Block::default().title("Title").borders(Borders::ALL).border_style(title_style));
    frame.render_widget(title_input, chunks[0]);

    // Description input
    let desc_style = if app.input_field == InputField::Description {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let desc_input = Paragraph::new(app.description_buffer.as_str())
        .block(Block::default().title("Description (optional)").borders(Borders::ALL).border_style(desc_style));
    frame.render_widget(desc_input, chunks[1]);

    // Priority selector
    let priority_style = if app.input_field == InputField::Priority {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let priority_text = format!("< {} >", app.priority_selection);
    let priority_input = Paragraph::new(priority_text)
        .block(Block::default().title("Priority (Space to cycle)").borders(Borders::ALL).border_style(priority_style));
    frame.render_widget(priority_input, chunks[2]);
}

fn render_move_card(frame: &mut Frame, app: &App) {
    let Some(view) = &app.board_view else {
        return;
    };

    let area = centered_rect(60, 30, frame.area());
    frame.render_widget(Clear, area);

    let items: Vec<ListItem> = view
        .columns
        .iter()
        .enumerate()
        .map(|(idx, col)| {
            let style = if idx == app.target_column {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(Span::styled(&col.name, style)))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(" Move to Column ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Magenta)),
    );

    frame.render_widget(list, area);
}

fn render_add_comment(frame: &mut Frame, app: &App) {
    let area = centered_rect(60, 30, frame.area());
    frame.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Min(3), // Input area
            Constraint::Length(1), // Spacer
        ])
        .split(area);

    let block = Block::default()
        .title(" Add Comment ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));
    frame.render_widget(block, area);

    let input = Paragraph::new(app.comment_buffer.as_str())
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow)),
        );
    frame.render_widget(input, chunks[0]);
}

fn render_confirm(frame: &mut Frame, app: &App) {
    let area = centered_rect(40, 20, frame.area());
    frame.render_widget(Clear, area);

    let message = match &app.pending_action {
        Some(crate::app::PendingAction::DeleteCard(_)) => "Delete this card?",
        None => "Confirm action?",
    };

    let paragraph = Paragraph::new(vec![
        Line::from(""),
        Line::from(Span::styled(message, Style::default().add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from("Press 'y' to confirm, 'n' or Esc to cancel"),
    ])
    .block(
        Block::default()
            .title(" Confirm ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red)),
    );

    frame.render_widget(paragraph, area);
}

fn render_full_screen_card(frame: &mut Frame, app: &App, area: Rect) {
    let Some(card) = app.selected_card_data() else {
        let empty = Paragraph::new("No card selected.")
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(empty, area);
        return;
    };

    // Layout: Title bar | Metadata | Tab bar | Content
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Title bar
            Constraint::Length(3), // Metadata row
            Constraint::Length(1), // Tab bar
            Constraint::Min(0),    // Content
        ])
        .split(area);

    // Title bar: #N [Type] Title
    let title_text = format!(
        "#{} [{}] {}",
        card.short_id,
        card.card_type.short(),
        card.title
    );
    let title_bar = Paragraph::new(Line::from(vec![
        Span::styled(title_text, Style::default().add_modifier(Modifier::BOLD)),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    frame.render_widget(title_bar, chunks[0]);

    // Metadata row
    let status_color = match card.status {
        CardStatus::Active => Color::Green,
        CardStatus::Blocked => Color::Red,
        CardStatus::Completed => Color::Blue,
        CardStatus::Archived => Color::DarkGray,
    };
    let assignee_text = card.assignee.as_deref().unwrap_or("-");
    let metadata = Paragraph::new(Line::from(vec![
        Span::styled("Priority: ", Style::default().fg(Color::Gray)),
        Span::styled(
            card.priority.to_string(),
            Style::default().fg(priority_color(card.priority)),
        ),
        Span::raw("    "),
        Span::styled("Status: ", Style::default().fg(Color::Gray)),
        Span::styled(card.status.to_string(), Style::default().fg(status_color)),
        Span::raw("    "),
        Span::styled("Assignee: ", Style::default().fg(Color::Gray)),
        Span::raw(assignee_text),
        Span::raw("    "),
        Span::styled(
            card.created_at.format("%Y-%m-%d").to_string(),
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    frame.render_widget(metadata, chunks[1]);

    // Tab bar
    let tab_bar = render_tab_bar(app.fullscreen_tab);
    frame.render_widget(tab_bar, chunks[2]);

    // Content based on selected tab
    match app.fullscreen_tab {
        FullScreenTab::Description => {
            render_description_tab(frame, card.description.as_deref(), app.fullscreen_scroll, chunks[3]);
        }
        FullScreenTab::Comments => {
            render_comments_tab(frame, &app.card_comments, app.fullscreen_scroll, chunks[3]);
        }
        FullScreenTab::History => {
            render_history_tab(frame, &app.card_activities, app.fullscreen_scroll, chunks[3]);
        }
        FullScreenTab::GitRefs => {
            render_git_refs_tab(frame, &app.card_git_refs, app.fullscreen_scroll, chunks[3]);
        }
        FullScreenTab::Children => {
            render_children_tab(frame, app, chunks[3]);
        }
    }
}

fn render_tab_bar(active_tab: FullScreenTab) -> Paragraph<'static> {
    let tabs = vec![
        ("D", "escription", FullScreenTab::Description),
        ("C", "omments", FullScreenTab::Comments),
        ("H", "istory", FullScreenTab::History),
        ("G", "it", FullScreenTab::GitRefs),
        ("S", "ub-cards", FullScreenTab::Children),
    ];

    let mut spans = Vec::new();
    for (i, (key, label, tab)) in tabs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }

        let is_active = *tab == active_tab;
        if is_active {
            spans.push(Span::styled(
                format!("[{}]{}", key, label),
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                format!("[{}]", key),
                Style::default().fg(Color::Yellow),
            ));
            spans.push(Span::styled(*label, Style::default().fg(Color::DarkGray)));
        }
    }

    Paragraph::new(Line::from(spans)).style(Style::default())
}

fn render_description_tab(frame: &mut Frame, description: Option<&str>, scroll: usize, area: Rect) {
    let description = description.unwrap_or("No description.");
    let desc_lines: Vec<Line> = description
        .lines()
        .skip(scroll)
        .map(|line| Line::from(line))
        .collect();

    let description_block = Paragraph::new(desc_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(" Description ")
                .borders(Borders::ALL),
        );
    frame.render_widget(description_block, area);
}

fn render_comments_tab(frame: &mut Frame, comments: &[Comment], scroll: usize, area: Rect) {
    if comments.is_empty() {
        render_placeholder_tab(frame, "Comments", "No comments yet", area);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    for comment in comments.iter().skip(scroll) {
        let timestamp = comment.created_at.format("%Y-%m-%d %H:%M").to_string();

        // Header line: author · timestamp
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {} ", comment.author),
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("· {}", timestamp),
                Style::default().fg(Color::DarkGray),
            ),
        ]));

        // Content lines (indented)
        for content_line in comment.content.lines() {
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::raw(content_line),
            ]));
        }

        // Blank line between comments
        lines.push(Line::from(""));
    }

    let content = Paragraph::new(lines)
        .block(
            Block::default()
                .title(format!(" Comments ({}) ", comments.len()))
                .borders(Borders::ALL),
        );
    frame.render_widget(content, area);
}

fn render_placeholder_tab(frame: &mut Frame, title: &str, message: &str, area: Rect) {
    let content = Paragraph::new(vec![
        Line::from(""),
        Line::from(Span::styled(
            message,
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(
        Block::default()
            .title(format!(" {} ", title))
            .borders(Borders::ALL),
    );
    frame.render_widget(content, area);
}

fn render_history_tab(frame: &mut Frame, activities: &[Activity], scroll: usize, area: Rect) {
    if activities.is_empty() {
        render_placeholder_tab(frame, "History", "No activity recorded yet", area);
        return;
    }

    let lines: Vec<Line> = activities
        .iter()
        .skip(scroll)
        .map(|activity| {
            let timestamp = activity.created_at.format("%Y-%m-%d %H:%M").to_string();
            let action_text = format_activity_action(&activity.action);

            Line::from(vec![
                Span::styled(
                    format!("  {}  ", timestamp),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!("{:<12}", activity.actor),
                    Style::default().fg(Color::Cyan),
                ),
                Span::raw(action_text),
            ])
        })
        .collect();

    let content = Paragraph::new(lines)
        .block(
            Block::default()
                .title(format!(" History ({}) ", activities.len()))
                .borders(Borders::ALL),
        );
    frame.render_widget(content, area);
}

fn format_activity_action(action: &ActivityAction) -> String {
    match action {
        ActivityAction::Created => "Created card".to_string(),
        ActivityAction::Updated => "Updated card".to_string(),
        ActivityAction::Moved { .. } => "Moved card".to_string(),
        ActivityAction::Commented => "Added comment".to_string(),
        ActivityAction::LabelAdded { .. } => "Added label".to_string(),
        ActivityAction::LabelRemoved { .. } => "Removed label".to_string(),
        ActivityAction::AssigneeChanged { new_assignee, .. } => {
            match new_assignee {
                Some(a) => format!("Assigned to {}", a),
                None => "Unassigned".to_string(),
            }
        }
        ActivityAction::StatusChanged { old_status, new_status } => {
            format!("Status: {} → {}", old_status, new_status)
        }
        ActivityAction::GitCommitLinked { commit_hash, branch_name } => {
            let branch = branch_name.as_deref().unwrap_or("");
            format!("Linked commit {} ({})", &commit_hash[..7.min(commit_hash.len())], branch)
        }
        ActivityAction::GitCommitUnlinked { commit_hash } => {
            format!("Unlinked commit {}", &commit_hash[..7.min(commit_hash.len())])
        }
    }
}

fn render_children_tab(frame: &mut Frame, app: &App, area: Rect) {
    let children = &app.card_children;

    if children.is_empty() {
        render_placeholder_tab(frame, "Child Cards", "No child cards", area);
        return;
    }

    // Calculate completion stats
    let completed = children.iter().filter(|c| c.status == CardStatus::Completed).count();
    let total = children.len();

    // Get column names for display
    let column_names: std::collections::HashMap<_, _> = app
        .board_view
        .as_ref()
        .map(|v| v.columns.iter().map(|c| (c.id, c.name.as_str())).collect())
        .unwrap_or_default();

    let lines: Vec<Line> = children
        .iter()
        .skip(app.fullscreen_scroll)
        .map(|child| {
            let status_indicator = if child.status == CardStatus::Completed {
                Span::styled("✓ ", Style::default().fg(Color::Green))
            } else {
                Span::raw("  ")
            };

            let column_name = column_names.get(&child.column_id).unwrap_or(&"?");

            Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("#{:<3}", child.short_id),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!("[{}] ", child.card_type.short()),
                    Style::default().fg(Color::Cyan),
                ),
                status_indicator,
                Span::raw(truncate(&child.title, 40)),
                Span::raw("  "),
                Span::styled(
                    format!("{:<12}", column_name),
                    Style::default().fg(Color::Yellow),
                ),
            ])
        })
        .collect();

    let title = format!(" Child Cards ({}/{} complete) ", completed, total);
    let content = Paragraph::new(lines)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL),
        );
    frame.render_widget(content, area);
}

fn render_git_refs_tab(frame: &mut Frame, refs: &[GitReference], scroll: usize, area: Rect) {
    if refs.is_empty() {
        render_placeholder_tab(frame, "Git References", "No commits linked yet", area);
        return;
    }

    let lines: Vec<Line> = refs
        .iter()
        .skip(scroll)
        .map(|git_ref| {
            let branch = git_ref.branch_name.as_deref().unwrap_or("-");
            let date = git_ref.created_at.format("%Y-%m-%d").to_string();

            Line::from(vec![
                Span::styled(
                    format!("  {}  ", git_ref.short_hash),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<12}", branch),
                    Style::default().fg(Color::Cyan),
                ),
                Span::styled(
                    date,
                    Style::default().fg(Color::DarkGray),
                ),
            ])
        })
        .collect();

    let content = Paragraph::new(lines)
        .block(
            Block::default()
                .title(format!(" Git References ({}) ", refs.len()))
                .borders(Borders::ALL),
        );
    frame.render_widget(content, area);
}

/// Create a centered rectangle.
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn priority_color(priority: Priority) -> Color {
    match priority {
        Priority::Critical => Color::Red,
        Priority::High => Color::Yellow,
        Priority::Medium => Color::Blue,
        Priority::Low => Color::Gray,
    }
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() > max_len {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    } else {
        s.to_string()
    }
}
