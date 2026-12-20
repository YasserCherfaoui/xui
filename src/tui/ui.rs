use crate::text::{
    format_display_text, media_item_label, media_summary_badge, truncate_to_display_width,
};
use crate::tui::app::{App, PopupMode};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App) {
    let constraints = if app.show_help {
        vec![
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
            Constraint::Length(2),
        ]
    } else {
        vec![
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(2),
        ]
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(frame.area());

    render_header(frame, app, chunks[0]);
    render_main(frame, app, chunks[1]);

    if app.show_help {
        render_help_bar(frame, chunks[2]);
        render_status_bar(frame, app, chunks[3]);
    } else {
        render_status_bar(frame, app, chunks[2]);
    }

    if let Some(popup) = &app.popup {
        render_popup(frame, app, popup);
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let loading_badge = if app.loading { "  [loading...]" } else { "" };
    let title = Line::from(vec![
        Span::styled(
            " xui ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  Home Feed  •  profile: {}{loading_badge}",
            app.profile
        )),
    ]);
    let header = Paragraph::new(title).block(Block::default().borders(Borders::ALL));
    frame.render_widget(header, area);
}

fn render_main(frame: &mut Frame, app: &App, area: Rect) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    render_feed_list(frame, app, panes[0]);
    render_detail_pane(frame, app, panes[1]);
}

fn render_feed_list(frame: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = if app.posts.is_empty() {
        vec![ListItem::new(
            "No posts loaded yet. Press R to refresh or n to compose.",
        )]
    } else {
        app.posts
            .iter()
            .map(|p| {
                let display_text = format_display_text(&p.text, app.enable_bidi);
                let snippet = truncate_to_display_width(&display_text, 64);
                let mut spans = vec![Span::styled(
                    format!("@{} ", p.author.username),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )];
                if let Some(badge) = media_summary_badge(&p.media) {
                    spans.push(Span::styled(
                        format!("{badge} "),
                        Style::default().fg(Color::Magenta),
                    ));
                }
                spans.push(Span::raw(snippet));
                ListItem::new(Line::from(spans))
            })
            .collect()
    };

    let list = List::new(items)
        .block(
            Block::default()
                .title(format!(" Feed ({}) ", app.posts.len()))
                .borders(Borders::ALL),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");

    let mut state = ListState::default();
    if !app.posts.is_empty() {
        state.select(Some(app.selected));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_detail_pane(frame: &mut Frame, app: &App, area: Rect) {
    let content = if let Some(post) = app.selected_post() {
        let liked_mark = if post.liked { "♥" } else { "♡" };
        let repost_mark = if post.reposted { "↻*" } else { "↻" };
        let timestamp = post.created_at.as_deref().unwrap_or("unknown time");
        let author_name = format_display_text(&post.author.name, app.enable_bidi);
        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    author_name,
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("  @{}", post.author.username)),
            ]),
            Line::from(Span::styled(
                format!("id:{}  •  {}", post.id, timestamp),
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(""),
        ];
        for body_line in format_display_text(&post.text, app.enable_bidi).lines() {
            lines.push(Line::from(body_line.to_string()));
        }
        if !post.media.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Media (press o to open):",
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            )));
            for m in &post.media {
                lines.push(Line::from(Span::styled(
                    format!("  {}", media_item_label(m)),
                    Style::default().fg(Color::Magenta),
                )));
                if let Some(alt) = &m.alt_text {
                    if !alt.trim().is_empty() {
                        lines.push(Line::from(Span::styled(
                            format!("    alt: {}", format_display_text(alt, app.enable_bidi)),
                            Style::default().fg(Color::DarkGray),
                        )));
                    }
                }
                if let Some(url) = m.best_url() {
                    lines.push(Line::from(Span::styled(
                        format!("    {url}"),
                        Style::default().fg(Color::Blue),
                    )));
                }
            }
        }
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            format!(
                "{liked_mark} {}   {repost_mark} {}   ↩ {}",
                post.like_count, post.repost_count, post.reply_count
            ),
            Style::default().fg(Color::Yellow),
        )]));
        lines
    } else {
        vec![Line::from("Select a post to preview details.")]
    };

    let detail = Paragraph::new(content)
        .wrap(Wrap { trim: false })
        .block(Block::default().title(" Preview ").borders(Borders::ALL));
    frame.render_widget(detail, area);
}

fn render_help_bar(frame: &mut Frame, area: Rect) {
    let help = Paragraph::new(
        "j/k/↑/↓: nav  •  o: open media/post  •  l: like  •  t: repost  •  r: reply  •  q: quote  •  n: new  •  R: refresh  •  ?: help  •  Esc: cancel/quit",
    )
    .style(Style::default().fg(Color::Cyan))
    .block(Block::default().title(" Keybindings ").borders(Borders::ALL));
    frame.render_widget(help, area);
}

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let style = if app.error.is_some() {
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Green)
    };
    let state_label = if app.loading { "LOADING" } else { "IDLE" };
    let text = format!("[{state_label}] [{}] {}", app.profile, app.status);
    let bar = Paragraph::new(text).style(style).block(
        Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(bar, area);
}

fn render_popup(frame: &mut Frame, app: &App, popup: &PopupMode) {
    let title = match popup {
        PopupMode::NewPost => " New Post (Enter: send, Esc: cancel) ".to_string(),
        PopupMode::Reply { author, .. } => {
            format!(" Reply to @{author} (Enter: send, Esc: cancel) ")
        }
        PopupMode::Quote { author, .. } => {
            format!(" Quote @{author} (Enter: send, Esc: cancel) ")
        }
    };

    let area = centered_rect(70, 35, frame.area());
    frame.render_widget(Clear, area);
    let input = Paragraph::new(app.input.as_str())
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        );
    frame.render_widget(input, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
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
        .split(vertical[1])[1]
}
