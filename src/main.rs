use std::fs::File;
use std::io::self;
use std::path::Path;
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph},
    Terminal,
};

#[derive(Debug, Clone)]
pub struct Url(pub String);

#[derive(Debug)]
pub enum BrowserState {
    Idle,
    Fetching(Url),
    Rendering { text_context: String },
    Error(SystemError),
}

#[derive(Debug, Clone)]
pub enum SystemError {
    NetworkError(String),
    FileIoError(String),
    InvalidUrl,
}

pub struct MissionBrowser {
    pub state: BrowserState,
    pub history: Vec<Url>,
    pub history_pointer: usize,
    search_index: Vec<(String, String)>,
}

impl MissionBrowser {
    pub fn new() -> Self {
        let mut browser = Self {
            state: BrowserState::Idle,
            history: Vec::with_capacity(64),
            history_pointer: 0,
            search_index: Vec::new(),
        };

    browser.init_local_search();
    browser
    }

    fn init_local_search(&mut self) {
        self.search_index.push((
            "hello".to_string(),
            "https://example.com".to_string()
        ));
        self.search_index.push((
            "rust".to_string(),
            "https://www.rust-lang.org".to_string()
        ));
    }

    pub fn search(&self, query: &str) -> Option<&String> {
        let clean_quary = query.trim().to_lowercase();
        for (keyword, url) in &self.search_index {
            if keyword == &clean_quary {
                return Some(url);
            }
        }
        None
    }

    pub fn navigate(&mut self, raw_url: String) -> Result<(), SystemError> {
        if raw_url.is_empty() {
            return Err(SystemError::InvalidUrl);
        }

        let url = Url(raw_url);
        self.state = BrowserState::Fetching(url.clone());

        if self.history_pointer < self.history.len() {
            self.history.truncate(self.history_pointer);
        }
        self.history.push(url.clone());
        self.history_pointer = self.history.len();

        match self.fetch_page(&url.0) {
            Ok(html) => {
                let plain_text = html2text::from_read(html.as_bytes(), 80);
                self.state = BrowserState::Rendering { text_context: plain_text };
                Ok(())
            }
            Err(e) => {
                let err = SystemError::NetworkError(e.to_string());
                self.state = BrowserState::Error(err.clone());
                Err(err)
            }
        }
    }

    fn fetch_page(&self, url_str: &str) -> Result<String, reqwest::Error> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()?;

        let response = client.get(url_str).send()?;
        let body = response.text()?;
        Ok(body)
    }

    pub fn download_file(&self, url_str: &str, save_path: &str) -> Result<(), SystemError> {
        let client = reqwest::blocking::Client::new();
        let mut response = client.get(url_str)
            .send()
            .map_err(|e| SystemError::NetworkError(e.to_string()))?;

        let path = Path::new(save_path);
        let mut file = File::create(path)
            .map_err(|e| SystemError::FileIoError(e.to_string()))?;

        response.copy_to(&mut file)
            .map_err(|e| SystemError::FileIoError(e.to_string()))?;

        println!("[SUCCESS] Файл успешно скачан и сохранён в: {}", save_path);
        Ok(())
    }

    pub fn history_back(&mut self) -> Result<(), &'static str> {
        if self.history_pointer > 1 {
            self.history_pointer -= 1;
            let target_url = self.history[self.history_pointer - 1].clone();
            let _ = self.navigate(target_url.0);
            Ok(())
        } else {
            Err("Достигнуто начало истории")
        }
    }

    pub fn history_forward(&mut self) -> Result<(), &'static str> { 
        if self.history_pointer < self.history.len() {
            self.history_pointer += 1;
            let target_url = self.history[self.history_pointer - 1].clone();
            let _ = self.navigate(target_url.0);
            Ok(())
        } else {
           Err("Достигнуто самое новое состояние истории")
        }
    }
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut browser = MissionBrowser::new();
    let mut input_text = String::new();
    let mut status_message = String::from("Добро пожаловать в NASA TUI Browse! Введите 'hello' или URL и нажмите Enter.");

    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(5),
                    Constraint::Length(3),
                ])
                .split(f.size());

            let input_widget = Paragraph::new(input_text.as_str())
                .style(Style::default().fg(Color::Yellow))
                .block(Block::default().borders(Borders::ALL).title(" Адрестная строка / Поиск (Введите запрос и Enter "));
            f.render_widget(input_widget, chunks[0]);

            let content_text = match &browser.state {
                BrowserState::Idle => String::from("Система ожидает ввода команды... (Попробуйте ввести 'hello' или 'https://www.rust-lang.org')"),
                BrowserState::Fetching(url) => format!("Загрузка данных с объекта: {} ...", url.0),
                BrowserState::Rendering { text_context } => text_context.clone(),
                BrowserState::Error(err) => format!("КРИТИЧЕСКАЯ ОШИБКА: {:?}", err),
            };

            let content_widget = Paragraph::new(content_text)
                .style(Style::default().fg(Color::White))
                .block(Block::default().borders(Borders::ALL).title(" Обзор контента страницы "));
            f.render_widget(content_widget, chunks[1]);

            let status_widget = Paragraph::new(status_message.as_str())
                .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
                .block(Block::default().borders(Borders::ALL).title(" Управление: [Enter] - Перейти | [B] - Назад | [F] - Вперёд | [Q] - Выход "));
            f.render_widget(status_widget, chunks[2]);
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('Q') => {
                        break;
                    }
                    KeyCode::Enter => {
                        let query = input_text.clone();

                        match browser.navigate(query) {
                            Ok(_) => status_message = String::from("Успешно загружено!"),
                            Err(_) => status_message = String::from("Ошибка загрузки или неверный адрес!"),
                        }
                        input_text.clear();
                    }
                    KeyCode::Char('B') => {
                        match browser.history_back() {
                            Ok(_) => status_message = String::from("Переход назад по истории."),
                            Err(e) => status_message = e.to_string(),
                        }
                    }
                    KeyCode::Char('F') => {
                        match browser.history_forward() {
                            Ok(_) => status_message = String::from("Переход вперед по истории."),
                            Err(e) => status_message = e.to_string(),
                        }
                    }
                    KeyCode::Char(c) => {
                        input_text.push(c);
                    }
                    KeyCode::Backspace => {
                        input_text.pop();
                    }
                    _ => {}
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    println!("Работа браузера завершена.");
    Ok(())
}


    

