//! Every component and every state it has: the gallery shows exactly this list.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Rest,
    Hover,
    Focus,
    Pressed,
    /// On, chosen or open.
    On,
    Disabled,
    Loading,
    Empty,
    Error,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Rest => "rest",
            State::Hover => "hover",
            State::Focus => "focus",
            State::Pressed => "pressed",
            State::On => "on",
            State::Disabled => "disabled",
            State::Loading => "loading",
            State::Empty => "empty",
            State::Error => "error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    IconButton,
    Switch,
    Checkbox,
    Segmented,
    Input,
    Dropdown,
    Dialog,
    Tooltip,
    Toast,
    ProgressRing,
    TitleBar,
    SideBar,
    BottomBar,
    PageHeader,
    Section,
    Card,
    Row,
    EmptyState,
    PaletteSwatch,
    SetupGuide,
    AppPicker,
    IntervalEditor,
    UnlockEditor,
    FocusTimer,
    BlockScreen,
    LockWarning,
}

use State::{Disabled, Empty, Error, Focus, Hover, Loading, On, Pressed, Rest};

impl Kind {
    pub const ALL: [Kind; 27] = [
        Kind::Button,
        Kind::IconButton,
        Kind::Switch,
        Kind::Checkbox,
        Kind::Segmented,
        Kind::Input,
        Kind::Dropdown,
        Kind::Dialog,
        Kind::Tooltip,
        Kind::Toast,
        Kind::ProgressRing,
        Kind::TitleBar,
        Kind::SideBar,
        Kind::BottomBar,
        Kind::PageHeader,
        Kind::Section,
        Kind::Card,
        Kind::Row,
        Kind::EmptyState,
        Kind::PaletteSwatch,
        Kind::SetupGuide,
        Kind::AppPicker,
        Kind::IntervalEditor,
        Kind::UnlockEditor,
        Kind::FocusTimer,
        Kind::BlockScreen,
        Kind::LockWarning,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Button => "Button",
            Kind::IconButton => "IconButton",
            Kind::Switch => "Switch",
            Kind::Checkbox => "Checkbox",
            Kind::Segmented => "Segmented",
            Kind::Input => "Input",
            Kind::Dropdown => "Dropdown",
            Kind::Dialog => "Dialog",
            Kind::Tooltip => "Tooltip",
            Kind::Toast => "Toast",
            Kind::ProgressRing => "ProgressRing",
            Kind::TitleBar => "TitleBar",
            Kind::SideBar => "SideBar",
            Kind::BottomBar => "BottomBar",
            Kind::PageHeader => "PageHeader",
            Kind::Section => "Section",
            Kind::Card => "Card",
            Kind::Row => "Row",
            Kind::EmptyState => "EmptyState",
            Kind::PaletteSwatch => "PaletteSwatch",
            Kind::SetupGuide => "SetupGuide",
            Kind::AppPicker => "AppPicker",
            Kind::IntervalEditor => "IntervalEditor",
            Kind::UnlockEditor => "UnlockEditor",
            Kind::FocusTimer => "FocusTimer",
            Kind::BlockScreen => "BlockScreen",
            Kind::LockWarning => "LockWarning",
        }
    }

    pub fn is_base(self) -> bool {
        matches!(
            self,
            Kind::Button
                | Kind::IconButton
                | Kind::Switch
                | Kind::Checkbox
                | Kind::Segmented
                | Kind::Input
                | Kind::Dropdown
                | Kind::Dialog
                | Kind::Tooltip
                | Kind::Toast
                | Kind::ProgressRing
                | Kind::TitleBar
        )
    }

    pub fn states(self) -> &'static [State] {
        match self {
            Kind::Button => &[Rest, Hover, Focus, Pressed, Disabled, Loading],
            Kind::IconButton => &[Rest, Hover, Focus, Pressed, On, Disabled],
            Kind::Switch => &[Rest, Hover, Focus, On, Disabled],
            Kind::Checkbox => &[Rest, Hover, Focus, On, Disabled, Error],
            Kind::Segmented => &[Rest, Hover, Focus, Pressed, On, Disabled],
            Kind::Input => &[Rest, Hover, Focus, Disabled, Error, Empty],
            Kind::Dropdown => &[Rest, Hover, Focus, On, Disabled, Error, Empty],
            Kind::Dialog | Kind::BlockScreen => &[Rest, Loading, Error],
            Kind::Tooltip | Kind::TitleBar | Kind::LockWarning => &[Rest],
            Kind::Toast | Kind::EmptyState => &[Rest, Error],
            Kind::ProgressRing => &[Rest, On, Loading, Empty],
            Kind::SideBar | Kind::BottomBar => &[Rest, Hover, Focus],
            Kind::PageHeader => &[Rest, Loading],
            Kind::Section => &[Rest, Empty],
            Kind::Card => &[Rest, Hover, Focus, On, Error],
            Kind::Row => &[Rest, Hover, Focus, On, Disabled],
            Kind::PaletteSwatch => &[Rest, Hover, Focus, On],
            Kind::SetupGuide => &[Rest, Error, On],
            Kind::AppPicker => &[Rest, On, Empty, Loading],
            Kind::IntervalEditor | Kind::UnlockEditor => &[Rest, Error, Disabled],
            Kind::FocusTimer => &[Rest, On, Loading],
        }
    }
}
