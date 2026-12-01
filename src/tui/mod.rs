use std::pin::pin;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::Sender;
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

use crossterm::event::MouseEventKind;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::Cli;
use crate::Event;
use crate::EventChannel;
use crate::app::App;
use crate::create_network_thread;
use crate::create_slipmux_thread;
use crate::open_network_device;

pub use color::ColorTheme;
pub use ui_state::SelectedTab;
pub use ui_state::UiState;

mod color;
mod render;
mod ui_state;

/// Signal sendable into the terminal thread that no receive operations should be performed while
/// the Sender is set to true.
///
/// There is no back channel: Switching to lockout mode, there's at most one event (key) swallowed,
/// and that competes on a running thread with a process being started. Switching back from lockout
/// mode, whatever used to read events is already gone, so that component won't be reading any
/// more, and events queue up anyway.
static SET_LOCKOUT: std::sync::Mutex<Option<tokio::sync::watch::Sender<bool>>> =
    std::sync::Mutex::new(None);

/// Runs a dedicated thread that pulls interactions from keyboard and mouse and forwards them into
/// an event sender.
///
/// The process of reading input can be paused by signalling `true` over the lockout watch, which
/// pauses all receive operations. During such a lockout, the terminal can be repurposed
/// (practically, this is relevant for child processes).
///
/// Inside the terminal thread, asynchronous execution is used, as that easily allows selecting
/// (literally, when implemented through the `select` syscall) data from the user's input devices
/// and, without any polling or timeouts, from the application that may issue the lockouts.
///
/// Running synchronouosly was attempted for consistency with the rest of the application, but
/// needed timeouts, introduced raciness, and caused trouble with feedback on color support
/// probing. As the [ratatui
/// documentation](https://ratatui.rs/recipes/apps/spawn-vim/#:~:text=tokio) explains, using an
/// asynchronous input stream avoids such issues.
fn terminal_thread(sender: &Sender<Event>, receive_lockout: tokio::sync::watch::Receiver<bool>) {
    tokio::runtime::Builder::new_current_thread()
        .name("event-processing")
        .build()
        .unwrap()
        .block_on(terminal_task_unless_locked_out(sender, receive_lockout));
}

async fn terminal_task_unless_locked_out(
    sender: &Sender<Event>,
    mut receive_lockout: tokio::sync::watch::Receiver<bool>,
) {
    loop {
        futures::future::select(
            pin!(terminal_task(sender)),
            pin!(receive_lockout.wait_for(|&v| v)),
        )
        .await;
        receive_lockout.wait_for(|&v| !v).await.unwrap();
        sender.send(Event::TerminalRedraw).unwrap();
    }
}

async fn terminal_task(sender: &Sender<Event>) {
    use futures::StreamExt as _;
    let mut stream = crossterm::event::EventStream::new();
    loop {
        let event = stream.next().await.unwrap().unwrap();
        match event {
            crossterm::event::Event::Key(key) => {
                sender.send(Event::TerminalKey(key)).unwrap();
            }
            crossterm::event::Event::Mouse(mouse) => {
                if matches!(
                    mouse.kind,
                    MouseEventKind::ScrollDown | MouseEventKind::ScrollUp
                ) {
                    sender.send(Event::TerminalMouse(mouse)).unwrap();
                }
            }
            crossterm::event::Event::Resize(_columns, _rows) => {
                sender.send(Event::TerminalResize).unwrap();
            }
            _ => (),
        }
    }
}

fn create_terminal_thread(sender: Sender<Event>) -> JoinHandle<()> {
    let (send_lockout, receive_lockout) = tokio::sync::watch::channel(false);
    *SET_LOCKOUT.lock().unwrap() = Some(send_lockout);
    thread::spawn(move || terminal_thread(&sender, receive_lockout))
}

/// For the duration of a closure, makes the TUI not touch the terminal (e.g. while another
/// component spawns an editor or a game of pacman).
#[allow(
    clippy::significant_drop_tightening,
    reason = "see inner comment on mutex staying locked"
)]
pub fn hands_off_terminal<R>(f: impl FnOnce() -> R) -> R {
    use crossterm::execute;
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    use std::io::stdout;

    disable_raw_mode().unwrap();
    execute!(
        stdout(),
        crossterm::terminal::LeaveAlternateScreen,
        crossterm::event::DisableMouseCapture,
        crossterm::cursor::Show
    )
    .unwrap();

    // Mutex stays locked for the whole duration -- we could lock temporarily and make this a
    // counting affair, but if two components tried to keep the TUI out of the terminal, they'd get
    // in conflict about how they use it.
    let mut lockout_sender = SET_LOCKOUT.lock().unwrap();
    let lockout_sender = lockout_sender
        .as_mut()
        .expect("placed at terminal creation and never taken");
    lockout_sender.send(true).unwrap();

    let result = f();

    execute!(
        stdout(),
        crossterm::terminal::EnterAlternateScreen,
        crossterm::event::EnableMouseCapture,
        crossterm::cursor::Hide
    )
    .unwrap();
    enable_raw_mode().unwrap();
    lockout_sender.send(false).unwrap();

    result
}

pub fn start_tui(args: Cli, main_channel: EventChannel) {
    fn reset_terminal() {
        crossterm::terminal::disable_raw_mode().unwrap();
        crossterm::execute!(
            std::io::stdout(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::event::DisableMouseCapture,
            crossterm::cursor::Show
        )
        .unwrap();
    }

    let (event_sender, event_receiver) = main_channel;
    let slipmux_event_sender =
        create_slipmux_thread(event_sender.clone(), args.tty_path, args.baud);

    let network_event_sender = if let Some(network_name) = args.network {
        match open_network_device(&network_name) {
            Ok(dev) => Some(create_network_thread(
                event_sender.clone(),
                dev,
                &network_name,
            )),
            Err(err) => {
                println!("{err}");
                return;
            }
        }
    } else {
        None
    };

    // The UiState queries the terminal on creation for its colour theme
    // So we create it here early, before messing with the terminal ourselves
    let mut ui_state = UiState::new(&args.color_theme);

    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        reset_terminal();
        original_hook(panic);
    }));

    crossterm::terminal::enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    crossterm::execute!(
        stdout,
        crossterm::terminal::EnterAlternateScreen,
        crossterm::event::EnableMouseCapture,
        crossterm::cursor::Hide
    )
    .unwrap();
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout)).unwrap();

    terminal.clear().unwrap();

    create_terminal_thread(event_sender.clone());

    let mut app = App::new(event_sender);
    let mut timeout_ms = 1000;

    terminal
        .draw(|frame| app.draw(&mut ui_state, frame))
        .unwrap();
    loop {
        match wait_for_and_process_next_event(
            &mut app,
            &mut ui_state,
            &event_receiver,
            &slipmux_event_sender,
            network_event_sender.as_ref(),
            timeout_ms,
        ) {
            ProcessEventResult::NothingToDo => {
                if ui_state.is_dirty() {
                    if ui_state.pending_clear {
                        // We can't run terminal.clear() because that would also query the cursor
                        // location and expect to be the one reading it -- but we're reading from
                        // another thread.
                        terminal.current_buffer_mut().reset();
                        terminal.swap_buffers();
                        ui_state.pending_clear = false;
                    }
                    terminal
                        .draw(|frame| app.draw(&mut ui_state, frame))
                        .unwrap();
                    ui_state.wash();
                }
                timeout_ms = 5000;
            }
            ProcessEventResult::Ok => {
                timeout_ms = 20;
            }
            ProcessEventResult::Terminate => break,
        }
    }

    reset_terminal();
}

pub enum ProcessEventResult {
    NothingToDo,
    Ok,
    Terminate,
}

pub fn wait_for_and_process_next_event(
    app: &mut App,
    ui_state: &mut UiState,
    event_channel: &Receiver<Event>,
    hardware_event_sender: &Sender<Event>,
    network_event_sender: Option<&Sender<Event>>,
    timeout_ms: u64,
) -> ProcessEventResult {
    let event = match event_channel.recv_timeout(Duration::from_millis(timeout_ms)) {
        Ok(event) => event,
        Err(RecvTimeoutError::Timeout) => {
            return ProcessEventResult::NothingToDo;
        }
        Err(RecvTimeoutError::Disconnected) => panic!(),
    };

    process_next_event(
        app,
        ui_state,
        event,
        hardware_event_sender,
        network_event_sender,
    )
}

pub fn process_next_event(
    app: &mut App,
    ui_state: &mut UiState,
    event: Event,
    hardware_event_sender: &Sender<Event>,
    network_event_sender: Option<&Sender<Event>>,
) -> ProcessEventResult {
    match event {
        Event::Error(err) => {
            app.on_error(err);
        }
        Event::AppCommand(cmd) => {
            use crate::command::InternalCommand;
            match cmd {
                InternalCommand::Help(help) => help(app, Some(ui_state)),
                InternalCommand::ForceCmdsAvailable(fca) => fca(app, Some(ui_state)),
            }
        }
        Event::Diagnostic(msg) => {
            app.on_diagnostic_msg(&msg);
            ui_state.get_dirty_from_tab(SelectedTab::Diagnostic);
            ui_state.get_dirty_from_tab(SelectedTab::Overview);
        }
        Event::Configuration(data) => {
            app.on_configuration_msg(Some(ui_state), &data);
            ui_state.get_dirty_from_tab(SelectedTab::Configuration);
            ui_state.get_dirty_from_tab(SelectedTab::Overview);
        }
        Event::Packet(packet) => {
            app.on_packet(&packet);
            if let Some(n_e_sender) = network_event_sender {
                n_e_sender.send(Event::Packet(packet)).unwrap();
            }
            ui_state.get_dirty_from_tab(SelectedTab::Net);
        }
        Event::SendDiagnostic(d) => hardware_event_sender
            .send(Event::SendDiagnostic(d))
            .unwrap(),
        Event::SendConfiguration(c) => {
            hardware_event_sender
                .send(Event::SendConfiguration(c))
                .unwrap();
            ui_state.get_dirty_from_tab(SelectedTab::Configuration);
            ui_state.get_dirty_from_tab(SelectedTab::Overview);
        }
        Event::SendPacket(packet) => {
            app.off_packet(&packet);
            hardware_event_sender
                .send(Event::SendPacket(packet))
                .unwrap();
            ui_state.get_dirty_from_tab(SelectedTab::Net);
        }
        Event::SerialConnect(tty_name) => {
            app.on_connect();
            ui_state.set_device_path(tty_name);
        }
        Event::SerialDisconnect => {
            app.on_disconnect();
            ui_state.clear_device_path();
        }
        Event::TerminalString(_msg) => (),
        Event::TerminalKey(key) => {
            if !app.on_key(Some(ui_state), key) {
                return ProcessEventResult::Terminate;
            }
        }
        Event::TerminalMouse(mouse) => {
            ui_state.on_mouse(mouse);
        }
        Event::TerminalRedraw => {
            ui_state.get_dirty();
            ui_state.pending_clear = true;
        }
        Event::TerminalResize | Event::TerminalEOF => ui_state.get_dirty(),
        Event::NetworkConnect(interface_name) => {
            ui_state.set_iface_name(interface_name);
        }
    }

    ProcessEventResult::Ok
}
