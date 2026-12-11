use crate::*;
use std::sync::mpsc::Receiver;

use rune::{TextEdit, Tx};

use library::Library;

/// A lane of the current mix (a stem, or one channel of the file), with its own
/// mute, solo and volume.
pub(crate) struct Lane {
    pub name: String,
    pub clip: audio::Clip,
    pub volume: f32,
    pub muted: bool,
    pub solo: bool,
    /// Play only this channel of `clip`, duplicated to both sides (the L and R lanes).
    pub pick: Option<usize>,
    /// Stereo placement: multiplies the left and right outputs.
    pub pan: [f32; 2],
}

pub(crate) struct State {
    pub lib: Library,
    pub clip: Option<audio::Clip>,
    pub index: Option<usize>,
    pub engine: Option<audio::Engine>,
    pub engine_song: Option<usize>,
    /// Whether the open engine is the multitrack mix, to rebuild it when the mode changes.
    pub engine_multi: bool,
    pub speed: f32,
    /// Selection start/end in seconds.
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub looping: bool,
    pub playhead: f64,
    pub playing: bool,
    /// Start of the waveform drag in seconds, while a selection is being made.
    pub drag_from: Option<f64>,
    /// While dragging an edge of the selection: `true` for B, `false` for A.
    pub drag_edge: Option<bool>,
    /// The saved fragment being edited in place, if any.
    pub editing: Option<usize>,
    pub edit: TextEdit,
    /// The tags typed for the fragment being saved, separated by commas.
    pub tag_edit: TextEdit,
    /// The fragment picked in the tracks view: its band and its name chip light up.
    pub active_frag: Option<usize>,
    /// The name card over a fresh selection, its field prefilled; `None` when it is closed.
    pub draft: Option<TextEdit>,
    /// The fragment whose name is being typed in its own chip.
    pub renaming: Option<usize>,
    pub rename: TextEdit,
    /// The cursor where the click run on the waveform started, to undo its jump on a pick.
    pub press_head: f64,
    /// Whether the pointer has moved since the press.
    pub drag_moved: bool,
    /// A double press already picked a fragment, so letting go must do nothing.
    pub press_seek: bool,
    /// The A (or B) second being typed in the editing banner: `true` for B.
    pub tuning: Option<(bool, TextEdit)>,
    /// What just happened, over the workspace, and when it goes away.
    pub notice: Option<(String, f64)>,
    /// The key of the control that opened the fragment menu, so it anchors there.
    pub frag_menu_at: Option<String>,
    /// Saved fragments picked for the joined loop, in the order they were picked.
    pub join_sel: Vec<usize>,
    /// The tag the strip filters by; `None` shows them all.
    pub frag_filter: Option<String>,
    /// Fragment search inside the Fragments tab.
    pub frag_query: TextEdit,
    pub status: String,
    /// A file drag from another app is over the window.
    pub drop_hot: bool,
    /// The middle button is dragging the waveform sideways.
    pub panning: bool,
    /// The sidebar's search box and filter chips.
    pub query: TextEdit,
    pub filter: Filter,
    /// Waveform zoom (1 = the whole song) and where the visible window starts.
    pub zoom: f64,
    pub view0: f64,
    /// Width of the waveform in points, as last laid out; labels and the pointer map into it.
    pub wave_w: f32,
    /// How the waveform is drawn: peaks, RMS core or true min/max.
    pub wave_mode: settings::WaveMode,
    /// Seconds from the view start to the point grabbed on the navigator.
    pub nav_off: Option<f64>,
    pub settings: settings::Settings,
    /// The settings panel's open tab.
    pub settings_tab: SettingsTab,
    /// The action waiting for its new key, while the settings panel listens.
    pub capturing: Option<String>,
    pub show_settings: bool,
    /// The colour fields of the settings panel, one per role, as typed.
    pub color_drafts: [TextEdit; 12],
    /// Whether those fields were filled from the saved colours since the panel opened.
    pub drafts_seeded: bool,
    /// The installed-font picker is open, and what it filters by.
    pub font_picker: bool,
    pub font_query: TextEdit,
    /// The saved font was pushed to the window's font slots.
    pub font_applied: bool,
    /// yt-dlp and its download panel.
    pub ytdlp: ytdlp::YtDlp,
    pub metro: Option<metronome::Metronome>,
    pub metro_on: bool,
    /// Beats per minute of the click, and beats in a bar.
    pub bpm: f32,
    pub beat: u32,
    /// Seconds of silence before the A-B loop starts again.
    pub gap: f32,
    /// The separation environment and a running separation, if any.
    pub stems: stems::Stems,
    /// Tempo and meter found in the selected song, and whether the user set
    /// either by hand.
    pub detected_bpm: Option<f32>,
    pub user_bpm: bool,
    pub detected_beats: Option<u32>,
    pub user_beats: bool,
    /// The background tempo detector's answer, drained in `poll`.
    pub tempo_rx: Option<Receiver<tempo::Tempo>>,
    /// Multitrack playback: the mode, the decoded lanes, and its lazy loader.
    pub multi: bool,
    pub lanes: Vec<Lane>,
    /// The Normal mode lanes: one per channel of the open file.
    pub chans: Vec<Lane>,
    /// Whether the open engine mixes the channel lanes instead of one stereo voice.
    pub engine_chan_mix: bool,
    /// The Normal view mixes the file's real channels instead of its stereo downmix.
    pub layout_51: bool,
    /// The right sidebar, its tab, and the rows marked for bulk actions.
    pub sidebar_open: bool,
    /// The narrow-window sidebar shown over the content instead of beside it.
    pub sidebar_drawer: bool,
    pub side_tab: SideTab,
    pub song_sel: Vec<usize>,
    pub frag_sel: Vec<usize>,
    /// The fragment whose ⋮ menu is open.
    pub frag_menu: Option<usize>,
    /// Stems found on disk for the selected song, drawn in the mode switch.
    pub stem_count: usize,
    pub stems_loading: bool,
    pub stems_rx: Option<Receiver<(String, audio::Clip)>>,
    /// The song whose right-click menu is open, as a library index.
    pub song_menu: Option<usize>,
    /// The pictures of a video song, when it has any.
    pub video: Option<rune::Player>,
    /// Whether the video panel is shown, docked or floating.
    pub video_on: bool,
    /// The video panel as a floating window over the workbench instead of above the tracks.
    pub video_float: bool,
    /// Where the floating video sits, in window points.
    pub video_pos: (f32, f32),
    /// Height of the docked video panel in points.
    pub video_h: f32,
    /// The pointer is over the video, so its buttons show.
    pub video_hover: bool,
    /// Height and spot when the current drag started.
    pub video_h0: f32,
    pub video_pos0: (f32, f32),
    /// Size of the floating window: width and total height.
    pub video_size: (f32, f32),
    pub video_size0: (f32, f32),
    /// The floating window fills the workbench, or only shows its title bar.
    pub video_max: bool,
    pub video_min: bool,
}

/// Which songs the sidebar lists, and in what order.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum Filter {
    #[default]
    All,
    Fragments,
    HasStems,
    NoStems,
}

/// The two lists the right sidebar shows.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum SideTab {
    #[default]
    Songs,
    Fragments,
}

/// The settings panel's tabs: the interface, its colours, the shortcuts and yt-dlp.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum SettingsTab {
    #[default]
    Interface,
    Colors,
    Keys,
    Ytdlp,
}

impl SettingsTab {
    pub const ALL: [Self; 4] = [Self::Interface, Self::Colors, Self::Keys, Self::Ytdlp];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Colors => "settings-tab-colors",
            Self::Keys => "settings-tab-keys",
            Self::Interface => "settings-tab-interface",
            Self::Ytdlp => "settings-tab-ytdlp",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Colors => "Colores",
            Self::Keys => "Atajos",
            Self::Interface => "Interfaz",
            Self::Ytdlp => "YT-DLP",
        }
    }
}

impl Filter {
    pub const ALL: [Self; 4] = [Self::All, Self::Fragments, Self::HasStems, Self::NoStems];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::All => "filter-all",
            Self::Fragments => "filter-fragments",
            Self::HasStems => "filter-stems",
            Self::NoStems => "filter-no-stems",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::Fragments => "Con frag.",
            Self::HasStems => "Con stems",
            Self::NoStems => "Sin stems",
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::blank()
    }
}

impl State {
    /// Loads the saved library and settings. A blank state never touches disk,
    /// so tests and a failed save cannot overwrite the real files.
    pub(crate) fn load() -> Self {
        let mut s = Self::blank();
        s.settings = settings::Settings::load();
        s.ytdlp.dir = s
            .settings
            .downloads
            .clone()
            .unwrap_or_else(ytdlp::default_dir);
        if let Some(dir) = &s.settings.stem_dir {
            s.stems.set_base(dir.clone());
        }
        s.lib = Library::load();
        s.wave_mode = s.settings.wave_mode;
        s.gap = s.settings.gap;
        s
    }

    fn blank() -> Self {
        let settings = settings::Settings::default();
        let stems = stems::Stems::default();
        let mut s = Self {
            lib: Library::default(),
            clip: None,
            index: None,
            engine: None,
            engine_song: None,
            engine_multi: false,
            speed: 1.0,
            drop_hot: false,
            panning: false,
            query: TextEdit::new(""),
            filter: Filter::default(),
            a: None,
            b: None,
            looping: false,
            playhead: 0.0,
            playing: false,
            drag_from: None,
            drag_edge: None,
            editing: None,
            edit: TextEdit::new(""),
            tag_edit: TextEdit::new(""),
            active_frag: None,
            draft: None,
            renaming: None,
            rename: TextEdit::new(""),
            press_head: 0.0,
            drag_moved: false,
            press_seek: false,
            tuning: None,
            notice: None,
            frag_menu_at: None,
            join_sel: Vec::new(),
            frag_filter: None,
            frag_query: TextEdit::new(""),
            status: String::new(),
            zoom: 1.0,
            view0: 0.0,
            wave_w: 0.0,
            wave_mode: settings.wave_mode,
            nav_off: None,
            settings,
            settings_tab: SettingsTab::default(),
            capturing: None,
            show_settings: false,
            color_drafts: std::array::from_fn(|_| TextEdit::new("")),
            drafts_seeded: false,
            font_picker: false,
            font_query: TextEdit::new(""),
            font_applied: false,
            ytdlp: ytdlp::YtDlp::default(),
            metro: None,
            metro_on: false,
            bpm: 120.0,
            beat: 4,
            gap: 0.0,
            stems,
            detected_bpm: None,
            user_bpm: false,
            detected_beats: None,
            user_beats: false,
            tempo_rx: None,
            multi: false,
            lanes: Vec::new(),
            chans: Vec::new(),
            engine_chan_mix: false,
            layout_51: false,
            sidebar_open: true,
            sidebar_drawer: false,
            side_tab: SideTab::Songs,
            song_sel: Vec::new(),
            frag_sel: Vec::new(),
            frag_menu: None,
            stem_count: 0,
            stems_loading: false,
            stems_rx: None,
            song_menu: None,
            video: None,
            video_on: false,
            video_float: false,
            video_pos: (320.0, 96.0),
            video_h: 196.0,
            video_hover: false,
            video_h0: 196.0,
            video_pos0: (320.0, 96.0),
            video_size: (448.0, 282.0),
            video_size0: (448.0, 282.0),
            video_max: false,
            video_min: false,
        };
        s.gap = s.settings.gap;
        s
    }
}

impl State {
    /// Fills the colour fields from the saved overrides.
    pub(crate) fn seed_color_drafts(&mut self) {
        for (i, role) in settings::Role::ALL.iter().enumerate() {
            let hex = self.settings.colors.get(role.key()).cloned().unwrap_or_default();
            self.color_drafts[i] = TextEdit::new(hex);
        }
        self.drafts_seeded = true;
    }

    /// Applies what the colour fields hold and says whether anything changed.
    pub(crate) fn sync_color_drafts(&mut self) -> bool {
        let mut dirty = false;
        for (i, role) in settings::Role::ALL.iter().enumerate() {
            let text = self.color_drafts[i].text.trim().to_string();
            let current = self.settings.colors.get(role.key()).cloned();
            if text.is_empty() {
                if current.is_some() {
                    self.settings.set_color(*role, None);
                    dirty = true;
                }
            } else if rune::color::hex(&text).is_some() && current.as_deref() != Some(text.as_str()) {
                self.settings.set_color(*role, Some(text));
                dirty = true;
            }
        }
        if dirty {
            self.settings.save();
        }
        dirty
    }

    /// Says what just happened over the workspace, for a few seconds.
    pub(crate) fn notice(&mut self, text: impl Into<String>, tx: &mut Tx) {
        let until = tx.clock() + 3.0;
        self.notice = Some((text.into(), until));
        tx.wake_at(until);
    }
}

impl Lane {
    /// A lane that plays the whole clip, centred.
    pub(crate) fn full(name: String, clip: audio::Clip) -> Self {
        Self {
            name,
            clip,
            volume: 1.0,
            muted: false,
            solo: false,
            pick: None,
            pan: [1.0, 1.0],
        }
    }
}

pub(crate) use video::VideoDrag;

mod fragments;
mod metro;
mod mix;
mod session;
mod songs;
mod transport;
mod video;
mod zoom;
