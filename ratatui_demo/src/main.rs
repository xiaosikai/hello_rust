use crossterm::event::{self, Event, KeyCode};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
    Frame,
};

struct App {
    counter: i32,
}

impl App {
    fn draw(&self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(3)])
            .split(frame.area());

        let title = Paragraph::new("Simple Counter")
            .style(Style::default().fg(Color::Cyan))
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(title, chunks[0]);

        let body = Paragraph::new(Line::from(format!(
            "Counter: {}\n\nPress + / - to change, q to quit",
            self.counter
        )))
        .block(Block::default().borders(Borders::ALL));
        frame.render_widget(body, chunks[1]);
    }
}

fn main() -> std::io::Result<()> {
    let mut terminal = ratatui::init();
    let mut app = App { counter: 0 };

    loop {
        terminal.draw(|frame| app.draw(frame))?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('+') => app.counter += 1,
                KeyCode::Char('-') => app.counter -= 1,
                KeyCode::Char('q') => break,
                _ => {}
            }
        }
    }

    ratatui::restore();
    Ok(())
}
