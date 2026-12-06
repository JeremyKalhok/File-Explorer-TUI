use color_eyre::eyre::{Result, bail};
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event},
    prelude::{Line, Text},
    widgets::{Paragraph, Widget},
};
use serde::{Deserialize, Serialize};
use std::{env, fs};
use toml;

#[derive(Debug, Serialize, Deserialize)]
struct Config {
    variables: Variables,
    keybinds: Keybinds,
}

#[derive(Debug, Serialize, Deserialize)]
struct Variables {
    text_editor: String,
    show_hidden: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Keybinds {
    select: String,
    move_parent: String,
    up: String,
    down: String,
}

#[derive(Debug)]
struct Pwd {
    path: String,
    hidden_contents: Vec<String>,
    contents: Vec<String>,
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let args: Vec<String> = env::args().collect();
    let path = match args.as_slice() {
        [_] => String::from("."),                       // no args
        [_, p] => p.clone(),                            // 1 arg
        _ => bail!("Too many arguments, enter 0 or 1"), // else
    };

    let mut pwd = Pwd {
        path,
        hidden_contents: Vec::new(),
        contents: Vec::new(),
    };

    // load config file on program load
    let config_str = fs::read_to_string("variables.toml")?;
    let mut config: Config = toml::from_str(&config_str)?;

    ls(&mut pwd)?;

    let terminal = ratatui::init(); // initialize terminal
    let result = run(terminal, &mut config, &pwd);
    ratatui::restore(); // return terminal to normal

    // save variables to config file on program end
    fs::write("variables.toml", toml::to_string(&config)?)?;

    result
}

fn ls(pwd: &mut Pwd) -> Result<()> {
    for entry in fs::read_dir(&pwd.path)? {
        let entry_name = entry?.file_name();

        //
        if let Some(file_name) = entry_name.to_str() {
            if file_name.starts_with('.') {
                pwd.hidden_contents.push(String::from(file_name))
            } else {
                pwd.contents.push(String::from(file_name))
            }
        }
    }
    pwd.hidden_contents.sort();
    pwd.contents.sort();
    Ok(())
}

fn run(mut terminal: DefaultTerminal, config: &mut Config, pwd: &Pwd) -> Result<()> {
    loop {
        terminal.draw(|frame| render(frame, config, pwd))?;
        if let Event::Key(key) = event::read()? {
            match key.code {
                event::KeyCode::Char('q') => {
                    // press 'q' to break loop and exit program
                    break;
                }
                event::KeyCode::Char('a') => {
                    // press 'a' to toggle hidden file/directory visibility
                    toggle_hidden(&mut config.variables.show_hidden);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn render(frame: &mut Frame, config: &Config, pwd: &Pwd) {
    let mut lines: Vec<Line> = Vec::new();

    // only include hidden files if toggle set to true
    if config.variables.show_hidden {
        lines.extend(
            pwd.hidden_contents
                .iter()
                .map(|file| Line::from(file.as_str())),
        );
    }

    // create a new output line for each file name
    lines.extend(pwd.contents.iter().map(|file| Line::from(file.as_str())));

    Paragraph::new(Text::from(lines)).render(frame.area(), frame.buffer_mut());
}

fn toggle_hidden(show_hidden: &mut bool) {
    *show_hidden = !*show_hidden;
}
