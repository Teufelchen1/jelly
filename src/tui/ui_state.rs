use std::fmt::Write;

use crossterm::event::MouseEvent;
use crossterm::event::MouseEventKind;
use ratatui::style::Style;

use ratatui_widget_scrolling::ScrollState;

use super::ColorTheme;
use super::color::ColorPalette;
use crate::implinfo::ImplInfo;

#[derive(Default, Clone, Copy)]
pub enum SelectedTab {
    #[default]
    Overview,
    Diagnostic,
    Configuration,
    Commands,
    Net,
    Help,
    ErrorLog,
}

pub struct UiState {
    device_path: Option<String>,
    iface_name: Option<String>,
    pub overview_scroll: ScrollState,
    pub diagnostic_scroll: ScrollState,
    pub configuration_scroll: ScrollState,
    pub command_scroll: ScrollState,
    pub net_scroll: ScrollState,
    pub error_scroll: ScrollState,
    pub help_scroll: ScrollState,
    pub current_tab: SelectedTab,
    pub command_help_list: String,
    impl_info: ImplInfo,
    theme: ColorPalette,
    dirty: bool,
    pub pending_clear: bool,
}

impl UiState {
    pub fn new(color_theme: &ColorTheme) -> Self {
        Self {
            device_path: None,
            iface_name: None,

            current_tab: SelectedTab::Overview,

            overview_scroll: ScrollState::new(),
            diagnostic_scroll: ScrollState::new(),
            configuration_scroll: ScrollState::new(),
            command_scroll: ScrollState::new(),
            net_scroll: ScrollState::new(),
            error_scroll: ScrollState::new(),
            help_scroll: ScrollState::new(),

            command_help_list: String::new(),

            impl_info: ImplInfo::default(),

            theme: ColorPalette::from(color_theme),

            dirty: true,
            pending_clear: false,
        }
    }

    pub const fn border_style(&self) -> Style {
        self.theme.border()
    }

    pub const fn selected_style(&self) -> Style {
        self.theme.tab_selected()
    }

    pub const fn downlight(&self) -> Style {
        self.theme.downlight()
    }

    pub const fn title_style(&self) -> Style {
        self.theme.title()
    }

    pub fn set_command_help_list(&mut self, cmds: Vec<(String, String, String)>) {
        self.dirty = true;
        self.command_help_list.clear();
        for (cmd, description, help) in cmds {
            if help.is_empty() {
                let _ = writeln!(self.command_help_list, "{cmd:<20}: {description}");
            } else {
                let _ = writeln!(
                    self.command_help_list,
                    "{cmd:<20}: {description} | see --help for more information"
                );
            }
        }
    }

    pub fn set_impl_info(&mut self, info: ImplInfo) {
        self.dirty = true;
        self.impl_info = info;
    }

    pub fn set_board_name(&mut self, name: String) {
        self.dirty = true;
        self.impl_info.board = Some(name);
    }

    /// Sets RIOT OS version
    pub fn set_board_version(&mut self, version: String) {
        self.dirty = true;
        self.impl_info.os_name = Some("RIOT OS".into());
        self.impl_info.os_version = Some(version);
    }

    pub fn set_iface_name(&mut self, name: String) {
        self.dirty = true;
        self.iface_name = Some(name);
    }

    pub fn set_device_path(&mut self, path: String) {
        self.dirty = true;
        self.device_path = Some(path);
    }

    pub fn clear_device_path(&mut self) {
        self.dirty = true;
        self.device_path = None;
    }

    pub fn get_config(&self) -> String {
        format!(
            "OS: {} {}\nBoard: {} {}\n",
            self.impl_info
                .os_name
                .as_ref()
                .map_or("Unknown", |s| s.as_ref()),
            self.impl_info
                .os_version
                .as_ref()
                .map_or("", |s| s.as_ref()),
            self.impl_info
                .board
                .as_ref()
                .map_or("Unknown", |s| s.as_ref()),
            self.impl_info
                .device_id
                .as_ref()
                .map_or_else(Default::default, |s| hex::encode(&**s)),
        )
    }

    pub fn get_connection(&self) -> String {
        let net = match &self.iface_name {
            Some(iface_name) => {
                format!(" | Network via {iface_name}")
            }
            None => String::new(),
        };
        match &self.device_path {
            Some(device_path) => {
                format!("✅ connected via {device_path}{net}")
            }
            None => format!("❌ not connected, retrying..{net}"),
        }
    }

    pub const fn on_mouse(&mut self, mouse: MouseEvent) {
        self.dirty |= match mouse.kind {
            MouseEventKind::ScrollDown => self.scroll_down(),
            MouseEventKind::ScrollUp => self.scroll_up(),
            _ => false,
        }
    }

    // Returns True if a state change ocurred (which means we need to re-render)
    const fn scroll_down(&mut self) -> bool {
        match self.current_tab {
            SelectedTab::Overview => {
                let a = self.overview_scroll.scroll_down();
                let b = self.configuration_scroll.scroll_down();
                a || b
            }
            SelectedTab::Diagnostic => self.diagnostic_scroll.scroll_down(),
            SelectedTab::Configuration => self.configuration_scroll.scroll_down(),
            SelectedTab::Commands => self.command_scroll.scroll_down(),
            SelectedTab::Net => self.net_scroll.scroll_down(),
            SelectedTab::ErrorLog => self.error_scroll.scroll_down(),
            SelectedTab::Help => self.help_scroll.scroll_down(),
        }
    }

    // Returns True if a state change ocurred (which means we need to re-render)
    const fn scroll_up(&mut self) -> bool {
        match self.current_tab {
            SelectedTab::Overview => {
                let a = self.overview_scroll.scroll_up();
                let b = self.configuration_scroll.scroll_up();
                a || b
            }
            SelectedTab::Diagnostic => self.diagnostic_scroll.scroll_up(),
            SelectedTab::Configuration => self.configuration_scroll.scroll_up(),
            SelectedTab::Commands => self.command_scroll.scroll_up(),
            SelectedTab::Net => self.net_scroll.scroll_up(),
            SelectedTab::ErrorLog => self.error_scroll.scroll_up(),
            SelectedTab::Help => self.help_scroll.scroll_up(),
        }
    }

    pub const fn select_overview_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Overview);
        self.current_tab = SelectedTab::Overview;
    }

    pub const fn select_diagnostic_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Diagnostic);
        self.current_tab = SelectedTab::Diagnostic;
    }

    pub const fn select_configuration_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Configuration);
        self.current_tab = SelectedTab::Configuration;
    }

    pub const fn select_commands_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Commands);
        self.current_tab = SelectedTab::Commands;
    }

    pub const fn select_net_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Net);
        self.current_tab = SelectedTab::Net;
    }

    pub const fn select_error_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::ErrorLog);
        self.current_tab = SelectedTab::ErrorLog;
    }

    pub const fn select_help_view(&mut self) {
        self.dirty |= !matches!(self.current_tab, SelectedTab::Help);
        self.current_tab = SelectedTab::Help;
    }

    pub const fn get_dirty_from_tab(&mut self, _tab: SelectedTab) {
        self.dirty |= matches!(self.current_tab, _tab);
    }

    pub const fn get_dirty(&mut self) {
        self.dirty = true;
    }

    pub const fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub const fn wash(&mut self) {
        self.dirty = false;
    }
}
