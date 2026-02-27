use color_eyre::eyre::{Ok, Result};
use ratatui::Frame;
use ratatui::prelude::Widget;
use ratatui::widgets::Paragraph;
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event},
};

fn main() -> Result<()> {
    println!("Hello, world!");
    color_eyre::install()?;

    let terminal = ratatui::init(); // declare terminal
    let result = run(terminal); // run ratatui function using this terminal as
    // input

    ratatui::restore(); // return terminal to normal

    result
}

fn run(mut terminal: DefaultTerminal) -> Result<()> {
    loop {
        terminal.draw(render)?;
        if let Event::Key(key) = event::read()? {
            match key.code {
                event::KeyCode::Char('q') => {
                    // press 'q' to break loop and exit program
                    break;
                }
                _ => {} // any other key do nothing
            }
        }
    }
    Ok(())
}

fn render(frame: &mut Frame) {
    Paragraph::new("Hello from application").render(frame.area(), frame.buffer_mut());
}
