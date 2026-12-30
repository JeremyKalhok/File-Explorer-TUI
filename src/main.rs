use color_eyre::eyre::Result;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event},
    layout::{Constraint, Flex, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Clear, List, ListState, Padding, Paragraph},
};
use serde::{Deserialize, Serialize};
use std::cmp::min;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::{env, fs};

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
    hidden: char,
    select: char,
    move_parent: char,
    up: char,
    down: char,
    top: char,
    bottom: char,
    list_binds: char,
    move_file: char,
    filter: char,
    select_file: char,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum InputMode {
    Filter,
    MoveTo,
}

impl InputMode {
    fn title(&self) -> &'static str {
        match self {
            InputMode::Filter => "filter by",
            InputMode::MoveTo => "move to",
        }
    }
}

#[derive(Debug)]
struct Pwd {
    path: PathBuf,
    hidden_contents: Vec<String>,
    contents: Vec<String>,
    input_mode: Option<InputMode>,
    filter: String,
    move_to: String,
}

impl Pwd {
    fn visible_files(&self, show_hidden: bool) -> Vec<&String> {
        let mut files = Vec::new();
        if show_hidden {
            files.extend(self.hidden_contents.iter());
        }
        files.extend(self.contents.iter());

        if self.filter.is_empty() {
            files
        } else {
            files
                .into_iter()
                .filter(|file| file.contains(self.filter.as_str()))
                .collect()
        }
    }

    // return a pointer to the filter or move_to buffer depending on the input mode
    fn active_buffer_mut(&mut self) -> Option<&mut String> {
        match self.input_mode {
            Some(InputMode::Filter) => Some(&mut self.filter),
            Some(InputMode::MoveTo) => Some(&mut self.move_to),
            None => None,
        }
    }
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let config_dir = env::current_dir()?;

    let mut pwd = Pwd {
        path: config_dir.clone(),
        hidden_contents: Vec::new(),
        contents: Vec::new(),
        input_mode: None,
        filter: String::new(),
        move_to: String::new(),
    };

    // load config file on program load
    let config_str = fs::read_to_string("variables.toml")?;
    let mut config: Config = toml::from_str(&config_str)?;

    ls(&mut pwd)?;

    // initialize ratatui display list for ls contents
    let list_state = ListState::default().with_selected(Some(0));

    let terminal = ratatui::init();
    let result = run(terminal, &mut config, &mut pwd, list_state);
    ratatui::restore(); // return terminal to normal

    // save variables to config file on program end
    fs::write(config_dir.join("variables.toml"), toml::to_string(&config)?)?;

    result
}

fn ls(pwd: &mut Pwd) -> Result<()> {
    // don't carry over files when switching directories
    pwd.hidden_contents.clear();
    pwd.contents.clear();
    for entry in fs::read_dir(&pwd.path)? {
        let entry = entry?;
        let entry_name = entry.file_name();

        if let Some(file_name) = entry_name.to_str() {
            let mut file_name_str = String::from(file_name);
            if entry.path().is_dir() {
                file_name_str += "/";
            }
            // separate hidden and normal files/dirs in different lists
            if file_name_str.starts_with(".") {
                pwd.hidden_contents.push(file_name_str);
            } else {
                pwd.contents.push(file_name_str);
            }
        }
    }
    // sort directories to the tops of each list
    pwd.hidden_contents
        .sort_by(|a, b| (!a.contains("/"), a.as_str()).cmp(&(!b.contains("/"), b.as_str())));
    pwd.contents
        .sort_by(|a, b| (!a.contains("/"), a.as_str()).cmp(&(!b.contains("/"), b.as_str())));
    Ok(())
}

fn run(
    mut terminal: DefaultTerminal,
    config: &mut Config,
    pwd: &mut Pwd,
    mut list_state: ListState,
) -> Result<()> {
    let mut show_popup = false;

    loop {
        terminal.draw(|frame| render(frame, config, pwd, &mut list_state, show_popup))?;
        if let Event::Key(key) = event::read()? {
            if pwd.input_mode.is_some() {
                // an input box is open
                match key.code {
                    event::KeyCode::Esc => {
                        // clear filter buffer and return file list to normal if no matches are
                        // found
                        if pwd.visible_files(config.variables.show_hidden).is_empty() {
                            pwd.filter.clear();
                        }
                        pwd.input_mode = None;
                    }
                    event::KeyCode::Enter => {
                        if pwd.input_mode == Some(InputMode::MoveTo) {
                            todo!();
                        }
                    }
                    event::KeyCode::Backspace => {
                        if let Some(buffer) = pwd.active_buffer_mut() {
                            buffer.pop();
                        }
                    }
                    event::KeyCode::Char(c) => {
                        if let Some(buffer) = pwd.active_buffer_mut() {
                            buffer.push(c);
                        }
                    }
                    _ => {}
                }
                continue; // all keys get added to buffer as long as one exists (e.g. avoid q
                // closing the app while typing in buffer)
            }

            match key.code {
                event::KeyCode::Char('l')
                    if key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                {
                    pwd.filter.clear();
                }
                event::KeyCode::Char('q') => {
                    // // cd and quit
                    // env::set_current_dir(&pwd.path)?;
                    break;
                }
                code if code == event::KeyCode::Char(config.keybinds.hidden) => {
                    // press 'a' to toggle hidden file/directory visibility
                    config.variables.show_hidden = !config.variables.show_hidden;

                    if let Some(index) = list_state.selected() {
                        let hidden_len = pwd.hidden_contents.len();
                        if config.variables.show_hidden {
                            list_state.select(Some(index + hidden_len));
                        } else {
                            list_state.select(Some(index.saturating_sub(hidden_len)));
                        }
                    }
                }
                code if code == event::KeyCode::Up
                    || code == event::KeyCode::Char(config.keybinds.up) =>
                {
                    list_state.select_previous()
                }
                code if code == event::KeyCode::Down
                    || code == event::KeyCode::Char(config.keybinds.down) =>
                {
                    list_state.select_next()
                }
                code if code == event::KeyCode::Left
                    || code == event::KeyCode::Char(config.keybinds.move_parent) =>
                {
                    if let Some(parent) = pwd.path.parent() {
                        pwd.path = parent.to_path_buf();
                        ls(pwd)?;
                        list_state.select_first();
                    }
                }
                code if code == event::KeyCode::Right
                    || code == event::KeyCode::Enter
                    || code == event::KeyCode::Char(config.keybinds.select) =>
                {
                    if let Some(i) = list_state.selected() {
                        // can use copied because .get() returns a pointer
                        // must use clone after to return an owned value
                        // to the file variable
                        let file = pwd
                            .visible_files(config.variables.show_hidden)
                            .get(i)
                            .copied()
                            .cloned();

                        if let Some(mut file_name) = file {
                            handle_select(&mut file_name, pwd, &mut list_state)?;
                            ls(pwd)?;
                        }
                    }
                }
                code if code == event::KeyCode::Char(config.keybinds.top) => {
                    list_state.select_first()
                }
                code if code == event::KeyCode::Char(config.keybinds.bottom) => {
                    list_state.select_last()
                }
                code if code == event::KeyCode::Char(config.keybinds.list_binds) => {
                    show_popup = !show_popup
                }
                code if code == event::KeyCode::Char(config.keybinds.move_file) => {
                    pwd.input_mode = Some(InputMode::MoveTo);
                    // start from the current directory every time it opens
                    pwd.move_to = pwd.path.to_string_lossy().to_string();
                }
                code if code == event::KeyCode::Char(config.keybinds.filter) => {
                    pwd.input_mode = Some(InputMode::Filter);
                }
                _ => show_popup = false,
            }
        }
    }
    Ok(())
}

fn render(
    frame: &mut Frame,
    config: &Config,
    pwd: &Pwd,
    list_state: &mut ListState,
    show_popup: bool,
) {
    let constraints = [
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ];

    let layout = Layout::vertical(constraints);
    let [top, content, input_area, bottom, _] = frame.area().layout(&layout);

    let [title_area] = top.layout(&Layout::vertical([Constraint::Length(1)]).flex(Flex::Center));

    let title = Line::from(pwd.path.to_string_lossy());
    frame.render_widget(title.centered(), title_area);

    let files = pwd.visible_files(config.variables.show_hidden);

    // use this instead of list_state.selected() to
    // render the highlight on select manually using Span
    // instead of letting list_state handle it. Now it is
    // possible to scroll too far and select beyond the last element,
    // so need to cap the max scroll value as the min of
    // the current scroll, or the last index minus 1
    let selected = list_state
        .selected()
        .map(|i| min(i, files.len().saturating_sub(1)));

    let items: Vec<Line> = if files.is_empty() {
        vec![Line::from(Span::styled(
            "No matches",
            Style::new().fg(Color::Red),
        ))]
    } else {
        files
            .iter()
            .enumerate()
            .map(|(i, file)| {
                if Some(i) == selected {
                    Line::from(Span::styled(file.as_str(), Modifier::REVERSED))
                } else {
                    Line::from(file.as_str())
                }
            })
            .collect()
    };

    let list = List::new(items)
        .highlight_symbol("> ")
        .block(Block::default().padding(Padding::symmetric(10, 1)));
    frame.render_stateful_widget(list, content, list_state);

    if let Some(mode) = pwd.input_mode {
        let input_text = match mode {
            InputMode::Filter => pwd.filter.as_str(),
            InputMode::MoveTo => pwd.move_to.as_str(),
        };

        let block = Block::bordered().title(mode.title());
        let inner = block.inner(input_area); // the one text row below the border

        frame.render_widget(Paragraph::new(input_text).block(block), input_area);

        // put the terminal cursor after the typed text
        let text_width = Line::from(input_text).width() as u16;
        let cursor_x = (inner.x + text_width).min(inner.right().saturating_sub(1));
        frame.set_cursor_position((cursor_x, inner.y));
    }

    let status = Line::from(vec![Span::raw(format!(
        "Show Hidden: {} | Keybindings: '?' | Clear Filter: Ctrl+L",
        config.variables.show_hidden
    ))]);
    frame.render_widget(status.centered(), bottom);

    if show_popup {
        let binds = serde_json::to_value(&config.keybinds).unwrap_or_default();

        let lines: Vec<Line> = binds
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, key)| {
                let key = key.as_str().unwrap_or("?");
                Line::from(format!("{name:<12} {key}"))
            })
            .collect();

        let text = Text::from(lines);
        let title = "Keybinds";

        // +2 borders, +2 for one column of padding on each side
        let width = text.width().max(title.len()) as u16 + 4;
        // +2 for the top and bottom borders
        let height = text.height() as u16 + 2;

        let area = frame
            .area()
            .centered(Constraint::Length(width), Constraint::Length(height));

        let block = Block::bordered()
            .title(title)
            .padding(Padding::horizontal(1));

        frame.render_widget(Clear, area);
        frame.render_widget(Paragraph::new(text).block(block), area);
    }
}

fn handle_select(file: &mut String, pwd: &mut Pwd, list_state: &mut ListState) -> Result<()> {
    if file.contains("/") {
        file.pop(); // remove trailing slash before displaying path
        pwd.path = pwd.path.join(file);
        list_state.select_first();
    } else {
        Command::new("xdg-open")
            .arg(pwd.path.join(file))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
    }
    Ok(())
}
