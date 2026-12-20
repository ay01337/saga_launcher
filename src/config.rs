use crate::game::Install;
use crate::moddb::{SideFilter, SortBy};
use crate::paths;
use serde::{Deserialize, Serialize};

/// How the play control on sidebar instances works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LaunchStyle {
    /// A play button that starts the game on click.
    SingleClick,
    /// A small slider on the right of the row.
    SmallSlide,
    /// The instance icon turns into a play knob that is swiped across the whole row.
    #[default]
    LongSlide,
}

/// Order of the mods list inside an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModSort {
    /// Newest added first.
    Recent,
    /// Most recently updated (or added) first.
    Updated,
    #[default]
    Name,
    /// Biggest first.
    Size,
}

impl ModSort {
    pub const ALL: [ModSort; 4] = [ModSort::Recent, ModSort::Updated, ModSort::Name, ModSort::Size];
    pub fn label(self) -> &'static str {
        match self {
            ModSort::Recent => "Recent",
            ModSort::Updated => "Updated",
            ModSort::Name => "Name",
            ModSort::Size => "Size",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Game installs the user added from elsewhere (managed ones are discovered on disk).
    pub external_installs: Vec<Install>,
    pub close_on_launch: bool,
    pub ui_scale: f32,
    pub show_unstable: bool,
    pub allow_prerelease_mods: bool,
    pub browse_target: Option<String>,
    pub browse_sort: SortBy,
    pub browse_side: SideFilter,
    pub browse_compatible_only: bool,
    pub accent: usize,
    /// Smaller rows, paddings and controls everywhere.
    pub compact: bool,
    /// The window's X hides the launcher to the system tray instead of quitting.
    pub close_to_tray: bool,
    /// Ask before downloading the libraries a newly installed mod needs.
    pub ask_dependencies: bool,
    pub launch_style: LaunchStyle,
    pub mod_sort: ModSort,
    /// Look for a newer Saga Launcher release on GitHub at startup.
    pub check_updates: bool,
    /// first-start setup done or skipped
    pub setup_done: bool,
    /// keep a start menu shortcut
    pub start_menu_shortcut: bool,
    /// exe the shortcut points to
    pub shortcut_target: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            external_installs: vec![],
            close_on_launch: false,
            ui_scale: 1.0,
            show_unstable: false,
            allow_prerelease_mods: false,
            browse_target: None,
            browse_sort: SortBy::Relevance,
            browse_side: SideFilter::Any,
            browse_compatible_only: true,
            accent: 0,
            compact: false,
            close_to_tray: false,
            ask_dependencies: true,
            launch_style: LaunchStyle::LongSlide,
            mod_sort: ModSort::Name,
            check_updates: true,
            setup_done: false,
            start_menu_shortcut: true,
            shortcut_target: String::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        std::fs::read_to_string(paths::config_file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(paths::config_file(), t);
        }
    }
}
