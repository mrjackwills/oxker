use anyhow::Result;
use crossterm::{
    cursor::MoveTo,
    event::{self, DisableMouseCapture, Event},
    execute,
    terminal::{
        Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};
use parking_lot::Mutex;
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Position, Rect},
};
use std::{
    collections::HashSet,
    io::{self, Stdout, Write},
    sync::{Arc, atomic::Ordering},
    time::Duration,
};
use std::{sync::atomic::AtomicBool, time::Instant};
use tracing::error;

mod color_match;
mod draw_blocks;
mod gui_state;
mod redraw;
pub use redraw::Rerender;

pub use self::color_match::*;
pub use self::gui_state::{DeleteButton, GuiState, SelectablePanel, Status};
use crate::{
    Tx,
    app_data::{AppData, ChartsData, Columns, FilterBy},
    app_error::AppError,
    config::Config,
    input_handler::InputMessages,
};

const POLL_RATE: Duration = std::time::Duration::from_millis(50);

// could have a render struct, which takes in poll rate, and docker

pub struct Ui {
    app_data: Arc<Mutex<AppData>>,
    config: Config,
    cursor_position: Position,
    gui_state: Arc<Mutex<GuiState>>,
    input_tx: Tx<InputMessages>,
    is_running: Arc<AtomicBool>,
    now: Instant,
    rerender: Arc<Rerender>,
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl Ui {
    /// Enable mouse capture, but don't enable capture of all the mouse movements, doing so will improve performance, and is part of the fix for the weird mouse event output bug
    pub fn enable_mouse_capture() -> Result<()> {
        Ok(io::stdout().write_all(
            concat!(
                crossterm::csi!("?1000h"),
                crossterm::csi!("?1015h"),
                crossterm::csi!("?1006h"),
            )
            .as_bytes(),
        )?)
    }

    /// Create a new Ui struct, and execute the drawing loop
    pub async fn start(
        app_data: Arc<Mutex<AppData>>,
        gui_state: Arc<Mutex<GuiState>>,
        input_tx: Tx<InputMessages>,
        is_running: Arc<AtomicBool>,
        rerender: Arc<Rerender>,
    ) {
        match Self::setup_terminal() {
            Ok(mut terminal) => {
                let cursor_position = terminal.get_cursor_position().unwrap_or_default();
                let config = app_data.lock().config.clone();
                let mut ui = Self {
                    app_data,
                    config,
                    cursor_position,
                    gui_state,
                    input_tx,
                    is_running,
                    now: Instant::now(),
                    rerender,
                    terminal,
                };
                if let Err(e) = ui.draw_ui().await {
                    error!("{e}");
                }
                if let Err(e) = ui.reset_terminal() {
                    error!("{e}");
                }
            }
            _ => {
                error!("Terminal Error");
            }
        }
    }

    /// Setup the terminal for full-screen drawing mode, with mouse capture
    fn setup_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>> {
        Self::init_terminal()?;
        Self::new_terminal()
    }

    /// Create new terminal
    fn new_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>> {
        let backend = CrosstermBackend::new(io::stdout());
        Ok(Terminal::new(backend)?)
    }

    /// Initialise new terminal settings
    fn init_terminal() -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        Self::enable_mouse_capture()?;
        Ok(())
    }

    /// reset the terminal back to default settings
    pub fn reset_terminal(&mut self) -> Result<()> {
        execute!(
            self.terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        disable_raw_mode()?;
        self.terminal.set_cursor_position(self.cursor_position)?;
        Ok(self.terminal.show_cursor()?)
    }

    /// Prepare terminal for exec mode
    fn suspend_terminal(&mut self) -> Result<()> {
        execute!(
            self.terminal.backend_mut(),
            DisableMouseCapture,
            Clear(ClearType::All),
            MoveTo(0, 0)
        )?;
        disable_raw_mode()?;
        Ok(self.terminal.show_cursor()?)
    }

    /// Resume terminal after exec mode.
    fn resume_terminal(&mut self) -> Result<()> {
        enable_raw_mode()?;
        execute!(
            self.terminal.backend_mut(),
            Clear(ClearType::All),
            MoveTo(0, 0)
        )?;
        Self::enable_mouse_capture()?;
        self.terminal = Self::new_terminal()?;
        Ok(())
    }

    /// Draw the the error message ui, for 5 seconds, with a countdown
    async fn err_loop(&mut self, host: Option<String>) -> Result<(), AppError> {
        let mut seconds = 5;
        let colors = self.app_data.lock().config.app_colors;
        let keymap = self.app_data.lock().config.keymap.clone();
        let mut redraw = true;
        while self.is_running.load(Ordering::SeqCst) {
            if self.now.elapsed() >= std::time::Duration::from_secs(1) {
                seconds -= 1;
                self.now = Instant::now();
                redraw = true;
                if seconds < 1 {
                    break;
                }
            }

            if redraw
                && self
                    .terminal
                    .draw(|f| {
                        draw_blocks::error::draw(
                            &colors,
                            &AppError::DockerConnect,
                            f,
                            host.clone(),
                            &keymap,
                            Some(seconds),
                        );
                    })
                    .is_err()
            {
                return Err(AppError::Terminal);
            }
            if crossterm::event::poll(POLL_RATE).unwrap_or(false)
                && let Ok(event) = event::read()
                && let Event::Key(key) = event
                && key.kind == event::KeyEventKind::Press
            {
                self.input_tx
                    .send(InputMessages::ButtonPress((key.code, key.modifiers)))
                    .await
                    .ok();
            }
            redraw = false;
        }
        Ok(())
    }

    /// Check if the user has attempt to clear the screen, and if so clear and redraw
    fn check_clear(&mut self) {
        if self.rerender.get_clear() {
            self.terminal.clear().ok();
            self.rerender.update_draw();
        }
    }

    /// Use external docker cli to exec into a container
    async fn exec(&mut self) {
        let exec_mode = self.gui_state.lock().get_exec_mode();

        if let Some(mode) = exec_mode {
            // leave the tui before the exec session, but stay in the alternate screen
            self.suspend_terminal().ok();

            if let Err(e) = mode.run(self.terminal.size().ok()).await {
                self.app_data
                    .lock()
                    .set_error(e, &self.gui_state, Status::Error);
            }

            // restore the tui after the exec session
            self.resume_terminal().ok();
        }
        self.gui_state.lock().status_del(Status::Exec);
    }

    /// Use the previously redrawn time, the current time, the docker_interval, and the redraw struct, to calculate
    /// if the screen should be redrawn or not
    fn should_redraw(&self, previous: &mut Instant, docker_interval_ms: u128) -> bool {
        let result =
            self.rerender.swap_draw() || previous.elapsed().as_millis() >= docker_interval_ms;
        if result {
            *previous = std::time::Instant::now();
        }
        result
    }

    /// The loop for drawing the main UI to the terminal
    async fn gui_loop(&mut self) -> Result<(), AppError> {
        let docker_interval_ms = u128::from(self.app_data.lock().config.docker_interval_ms);
        let mut drawn_at = std::time::Instant::now();

        if let Ok(size) = self.terminal.size() {
            self.gui_state.lock().set_screen_width(size.width);
        }

        while self.is_running.load(Ordering::SeqCst) {
            if self.should_redraw(&mut drawn_at, docker_interval_ms) {
                // TODO this can be a tx/rx - with a single try attempt or a timeout? - ideally use crossfire
                // Or a tokio notify
                if self.gui_state.lock().get_exec_mode().is_some() {
                    self.exec().await;
                }

                if self
                    .terminal
                    .draw(|frame| {
                        let mut app_data = self.app_data.lock();
                        let mut gui_state = self.gui_state.lock();
                        let fd = FrameData::new(&app_data, &gui_state);
                        draw_frame(&mut app_data, &self.config, frame, &fd, &mut gui_state);
                    })
                    .is_err()
                {
                    return Err(AppError::Terminal);
                }
            }

            if crossterm::event::poll(POLL_RATE).unwrap_or(false)
                && let Ok(event) = event::read()
            {
                if let Event::Key(key) = event {
                    if key.kind == event::KeyEventKind::Press {
                        self.input_tx
                            .send(InputMessages::ButtonPress((key.code, key.modifiers)))
                            .await
                            .ok();
                    }
                } else if let Event::Mouse(m) = event {
                    match m.kind {
                        event::MouseEventKind::Down(_)
                        | event::MouseEventKind::ScrollDown
                        | event::MouseEventKind::ScrollUp => {
                            self.input_tx
                                .send(InputMessages::MouseEvent((m, m.modifiers)))
                                .await
                                .ok();
                        }
                        _ => (),
                    }
                } else if let Event::Resize(width, _) = event {
                    self.gui_state.lock().clear_area_map();
                    self.terminal.autoresize().ok();
                    self.gui_state.lock().set_screen_width(width);
                    // TODO think I need to handle the area map here somehow
                }
            }
            self.check_clear();
        }
        Ok(())
    }

    /// Draw either the Error, or main oxker ui, to the terminal
    async fn draw_ui(&mut self) -> Result<(), AppError> {
        let status = self.gui_state.lock().get_status();
        if let Some(Status::DockerConnect(msg)) = status
            .iter()
            .find(|s| matches!(s, Status::DockerConnect(_)))
        {
            self.err_loop(msg.clone()).await?;
        } else {
            self.gui_loop().await?;
        }
        Ok(())
    }
}

/// Frequent data required by multiple frame drawing functions
#[derive(Debug, Clone)]
pub struct FrameData {
    chart_data: Option<ChartsData>,
    columns: Columns,
    filter_by: FilterBy,
    filter_term: Option<String>,
    has_containers: bool,
    loading_icon: String,
    port_max_lens: (usize, usize, usize),
    status: HashSet<Status>,
}

impl FrameData {
    pub fn new(app_data: &AppData, gui_state: &GuiState) -> Self {
        let (filter_by, filter_term) = app_data.get_filter();
        Self {
            chart_data: app_data.get_chart_data(),
            columns: app_data.get_width(),
            filter_by,
            filter_term: filter_term.cloned(),
            has_containers: app_data.get_container_len() > 0,
            loading_icon: gui_state.get_loading().to_string(),
            port_max_lens: app_data.get_longest_port(),
            status: gui_state.get_status(),
        }
    }
}

/// Every area that one frame draws into
struct FrameLayout {
    header: Rect,
    /// Filter bar or log search bar
    bottom_bar: Option<Rect>,
    containers: Rect,
    logs: Option<Rect>,
    commands: Option<Rect>,
    charts: Option<(Rect, Rect)>,
    ports: Option<Rect>,
}

impl FrameLayout {
    fn new(area: Rect, fd: &FrameData, gui_state: &GuiState, config: &Config) -> Self {
        let show_logs = gui_state.get_show_logs();
        let bottom_bar_open =
            fd.status.contains(&Status::Filter) || fd.status.contains(&Status::SearchLogs);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints(if bottom_bar_open {
                vec![Constraint::Max(1), Constraint::Min(1), Constraint::Max(1)]
            } else {
                vec![Constraint::Max(1), Constraint::Min(1)]
            })
            .split(area);

        // Containers + logs above, charts + ports below
        let main_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints(if fd.has_containers {
                vec![Constraint::Percentage(75), Constraint::Percentage(25)]
            } else {
                vec![Constraint::Percentage(100), Constraint::Percentage(0)]
            })
            .split(rows[1]);

        let containers_logs = Layout::default()
            .direction(Direction::Vertical)
            .constraints(if show_logs {
                vec![
                    Constraint::Min(6),
                    Constraint::Percentage(gui_state.get_log_height()),
                ]
            } else {
                vec![Constraint::Percentage(100)]
            })
            .split(main_rows[0]);

        // Containers + docker commands
        let containers_commands = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(if fd.has_containers && !config.read_only {
                vec![Constraint::Percentage(90), Constraint::Percentage(10)]
            } else {
                vec![Constraint::Percentage(100)]
            })
            .split(containers_logs[0]);

        let charts_ports = fd.has_containers.then(|| {
            // Can calculate the max string length here, and then use that to keep the ports section as small as possible (+2 for some padding + border)
            let ports_len = u16::try_from(
                fd.port_max_lens
                    .0
                    .saturating_add(fd.port_max_lens.1)
                    .saturating_add(fd.port_max_lens.2)
                    .saturating_add(2),
            )
            .unwrap_or(26);

            let lower = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Min(1), Constraint::Max(ports_len)])
                .split(main_rows[1]);

            let charts = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(66), Constraint::Percentage(33)])
                .split(lower[0]);

            ((charts[0], charts[1]), lower[1])
        });
        let (charts, ports) = charts_ports.unzip();

        Self {
            header: rows[0],
            bottom_bar: rows.get(2).copied(),
            containers: containers_commands[0],
            logs: show_logs.then(|| containers_logs[1]),
            commands: containers_commands.get(1).copied(),
            charts,
            ports,
        }
    }
}

/// Draw the main ui to a frame of the terminal
fn draw_frame(
    app_data: &mut AppData,
    config: &Config,
    f: &mut Frame,
    fd: &FrameData,
    gui_state: &mut GuiState,
) {
    let contains_filter = fd.status.contains(&Status::Filter);

    if fd.status.contains(&Status::Inspect)
        && let Some(inspect_data) = app_data.get_inspect_data()
    {
        draw_blocks::inspect::draw(
            f,
            &config.app_colors,
            &inspect_data,
            gui_state,
            &config.keymap,
        );
    } else {
        let layout = FrameLayout::new(f.area(), fd, gui_state, config);

        draw_blocks::headers::draw(
            layout.header,
            &config.app_colors,
            f,
            fd,
            app_data.get_sorted(),
            gui_state,
            &config.keymap,
        );

        if let Some(rect) = layout.bottom_bar {
            if contains_filter {
                draw_blocks::filter::draw(
                    rect,
                    &config.app_colors,
                    f,
                    fd.filter_by,
                    fd.filter_term.as_deref(),
                );
            } else {
                draw_blocks::search_logs::draw(
                    rect,
                    &config.app_colors,
                    f,
                    app_data.gen_log_search().as_ref(),
                    &config.keymap,
                );
            }
        }

        draw_blocks::containers::draw(
            app_data,
            layout.containers,
            &config.app_colors,
            f,
            fd,
            gui_state,
        );

        if let Some(rect) = layout.logs {
            draw_blocks::logs::draw(app_data, rect, &config.app_colors, f, fd, gui_state);
        }

        if let Some(id) = gui_state.get_delete_container().as_ref() {
            match app_data.get_container_name_by_id(id) {
                // If a container is deleted outside of oxker but whilst the Delete Confirm dialog is open, it can get caught in kind of a dead lock situation
                // so if in that unique situation, just clear the delete_container id
                None => gui_state.set_delete_container(None),
                Some(name) => {
                    draw_blocks::delete_confirm::draw(
                        &config.app_colors,
                        f,
                        gui_state,
                        &config.keymap,
                        name,
                    );
                }
            }
        }

        // only draw the commands panel when it is visible
        if let Some(rect) = layout.commands {
            draw_blocks::commands::draw(app_data, rect, &config.app_colors, f, fd, gui_state);
        }

        // only draw charts + ports if there are containers
        if let (Some((chart_cpu_mem, chart_bandwidth)), Some(rect)) = (layout.charts, layout.ports)
        {
            draw_blocks::chart_cpu_mem::draw(chart_cpu_mem, &config.app_colors, f, fd);
            draw_blocks::chart_bandwidth::draw(chart_bandwidth, &config.app_colors, f, fd);

            draw_blocks::ports::draw(
                rect,
                &config.app_colors,
                f,
                fd.port_max_lens,
                app_data
                    .get_selected_ports()
                    .as_ref()
                    .map(|(ports, state)| (ports.as_slice(), *state)),
            );
        }

        // Check if error, and show popup if so
        if fd.status.contains(&Status::Help) {
            draw_blocks::help::draw(config, f);
        }
    }

    if let Some((text, instant)) = gui_state.info_box_text.clone() {
        draw_blocks::info::draw(&config.app_colors, f, gui_state, &instant, text.to_owned());
    }

    if let Some(error) = app_data.get_error() {
        draw_blocks::error::draw(&config.app_colors, &error, f, None, &config.keymap, None);
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameLayout, draw_blocks};
    use ratatui::layout::Rect;

    /// Every area of the layout, in the order that they are drawn
    fn all_areas(layout: &FrameLayout) -> Vec<Rect> {
        let mut areas = vec![layout.header, layout.containers];
        areas.extend(layout.bottom_bar);
        areas.extend(layout.logs);
        areas.extend(layout.commands);
        if let Some((cpu, bandwidth)) = layout.charts {
            areas.extend([cpu, bandwidth]);
        }
        areas.extend(layout.ports);
        areas
    }

    /// Each area has a size, sits inside the frame, and touches no other area
    fn assert_areas(area: Rect, layout: &FrameLayout) {
        let areas = all_areas(layout);

        for rect in &areas {
            assert!(rect.width > 0 && rect.height > 0, "{rect:?} has no size");
            assert_eq!(area.union(*rect), area, "{rect:?} is outside {area:?}");
        }

        for (id, first) in areas.iter().enumerate() {
            for second in &areas[id + 1..] {
                let overlap = first.intersection(*second);
                assert!(
                    overlap.width == 0 || overlap.height == 0,
                    "{first:?} overlaps {second:?}"
                );
            }
        }
    }

    #[test]
    fn test_frame_layout_areas() {
        let setup = draw_blocks::tests::test_setup(160, 30, true, true);
        let app_data = setup.app_data.lock();
        let layout = FrameLayout::new(
            setup.area,
            &setup.fd,
            &setup.gui_state.lock(),
            &app_data.config,
        );

        assert_areas(setup.area, &layout);
        assert!(layout.bottom_bar.is_none());
        assert!(layout.logs.is_some());
        assert!(layout.commands.is_some());
        assert!(layout.charts.is_some());
        assert!(layout.ports.is_some());
    }

    #[test]
    fn test_frame_layout_areas_no_containers() {
        let setup = draw_blocks::tests::test_setup(160, 30, true, false);
        let mut app_data = setup.app_data.lock();
        app_data.containers.items.clear();
        let gui_state = setup.gui_state.lock();
        let fd = super::FrameData::new(&app_data, &gui_state);
        let layout = FrameLayout::new(setup.area, &fd, &gui_state, &app_data.config);

        assert_areas(setup.area, &layout);
        assert!(layout.charts.is_none());
        assert!(layout.ports.is_none());
        assert!(layout.commands.is_none());
    }

    #[test]
    fn test_frame_layout_areas_with_bottom_bar() {
        let setup = draw_blocks::tests::test_setup(160, 30, true, true);
        setup.gui_state.lock().status_push(super::Status::Filter);
        let app_data = setup.app_data.lock();
        let gui_state = setup.gui_state.lock();
        let fd = super::FrameData::new(&app_data, &gui_state);
        let layout = FrameLayout::new(setup.area, &fd, &gui_state, &app_data.config);

        assert_areas(setup.area, &layout);
        assert!(layout.bottom_bar.is_some());
    }
}
