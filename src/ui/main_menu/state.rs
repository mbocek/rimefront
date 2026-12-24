use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Selection {
    Level(usize),
    /// A mission of the campaign at that index in the campaign list.
    Mission {
        campaign: usize,
        mission: usize,
    },
    Editor,
    Network,
    Replay(usize),
    /// A saved game at that index in the list, newest first.
    Save(usize),
    Quick,
    Generated,
    Random,
    /// A section with nothing in it yet.
    Nothing(MenuSection),
}

/// The groups along the left edge of the main menu; each shows its own list or page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuSection {
    Campaign,
    Quick,
    Generated,
    Random,
    Custom,
    Editor,
    Network,
    Replays,
    Saves,
}

impl MenuSection {
    pub(super) fn label(self) -> &'static str {
        match self {
            MenuSection::Campaign => tr("CAMPAIGN"),
            MenuSection::Quick => tr("QUICK BATTLE"),
            MenuSection::Generated => tr("MISSION GENERATOR"),
            MenuSection::Random => tr("RANDOM BATTLE"),
            MenuSection::Custom => tr("CUSTOM LEVELS"),
            MenuSection::Editor => tr("BATTLE EDITOR"),
            MenuSection::Network => tr("NETWORK BATTLE"),
            MenuSection::Replays => tr("REPLAYS"),
            MenuSection::Saves => tr("LOAD GAME"),
        }
    }

    /// Sections that are a single page need no list beside them.
    pub(super) fn has_list(self) -> bool {
        !matches!(
            self,
            MenuSection::Quick
                | MenuSection::Generated
                | MenuSection::Random
                | MenuSection::Editor
                | MenuSection::Network
        )
    }
}

/// The tiles of the start screen; each opens a screen with the sections that belong to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuGroup {
    Saves,
    Campaigns,
    Skirmish,
    Multiplayer,
    Editor,
    Replays,
}

impl MenuGroup {
    pub(super) const ALL: [MenuGroup; 6] = [
        MenuGroup::Saves,
        MenuGroup::Campaigns,
        MenuGroup::Skirmish,
        MenuGroup::Multiplayer,
        MenuGroup::Editor,
        MenuGroup::Replays,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            MenuGroup::Saves => tr("LOAD GAME"),
            MenuGroup::Campaigns => tr("CAMPAIGNS"),
            MenuGroup::Skirmish => tr("SKIRMISH"),
            MenuGroup::Multiplayer => tr("MULTIPLAYER"),
            MenuGroup::Editor => tr("EDITOR"),
            MenuGroup::Replays => tr("REPLAYS"),
        }
    }

    pub(super) fn blurb(self) -> &'static str {
        match self {
            MenuGroup::Saves => tr("Return to any of your saved battles"),
            MenuGroup::Campaigns => tr("Story missions for the Coalition and the Syndicate"),
            MenuGroup::Skirmish => tr("A battle against the computer, rolled or set up your way"),
            MenuGroup::Multiplayer => tr("Battles over the network, up to four players"),
            MenuGroup::Editor => tr("Set up battles, paint maps and play your own levels"),
            MenuGroup::Replays => tr("Watch your recent matches again"),
        }
    }

    /// The game model whose icon stands for the group.
    pub(super) fn icon(self) -> &'static str {
        match self {
            MenuGroup::Saves => "repair_truck",
            MenuGroup::Campaigns => "command_center",
            MenuGroup::Skirmish => "tank",
            MenuGroup::Multiplayer => "troop_carrier",
            MenuGroup::Editor => "engineer",
            MenuGroup::Replays => "scout",
        }
    }

    pub(super) fn sections(self) -> &'static [MenuSection] {
        match self {
            MenuGroup::Saves => &[MenuSection::Saves],
            MenuGroup::Campaigns => &[MenuSection::Campaign],
            MenuGroup::Skirmish => &[
                MenuSection::Quick,
                MenuSection::Generated,
                MenuSection::Random,
                MenuSection::Custom,
            ],
            MenuGroup::Multiplayer => &[MenuSection::Network],
            MenuGroup::Editor => &[MenuSection::Editor, MenuSection::Custom],
            MenuGroup::Replays => &[MenuSection::Replays],
        }
    }

    fn holding(section: MenuSection) -> MenuGroup {
        MenuGroup::ALL
            .into_iter()
            .find(|group| group.sections().contains(&section))
            .unwrap_or(MenuGroup::Campaigns)
    }
}

/// What the main menu shows: the start screen, or one group's sections.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Screen {
    Hub,
    Group(MenuGroup),
}

#[derive(Resource)]
pub struct MainMenu {
    pub(super) campaigns: Vec<Campaign>,
    pub(super) campaign_difficulty: Difficulty,
    pub(super) quick_faction: FactionChoice,
    pub(super) quick_difficulty: Difficulty,
    pub(super) quick_era: EraChoice,
    pub(super) screen: Screen,
    pub(super) needs_new_screen: bool,
    pub(super) entries: Vec<LevelEntry>,
    pub(super) replays: Vec<ReplaySummary>,
    pub(super) saves: Vec<StoredGame>,
    pub(super) selection: Selection,
    pub(super) options: SkirmishOptions,
    pub(super) random: RandomBattleOptions,
    /// The dice of the random battle on show; a new roll draws another.
    pub(super) random_seed: u64,
    pub(super) completed_missions: Vec<String>,
    /// The map picture of the level last shown, kept until another level is shown.
    pub(super) preview: Option<(LevelDefinition, Option<Color>, Handle<Image>)>,
    pub(super) message: Option<String>,
    pub(super) needs_rebuild: bool,
}

pub(super) fn all_levels() -> Vec<LevelEntry> {
    custom_levels(&custom_levels_directory())
}

impl MainMenu {
    pub(super) fn section(&self) -> MenuSection {
        match self.selection {
            Selection::Level(index) => match self.entries[index].source {
                LevelSource::Custom(_) => MenuSection::Custom,
                LevelSource::Campaign(_) | LevelSource::Skirmish => MenuSection::Campaign,
            },
            Selection::Mission { .. } => MenuSection::Campaign,
            Selection::Editor => MenuSection::Editor,
            Selection::Network => MenuSection::Network,
            Selection::Replay(_) => MenuSection::Replays,
            Selection::Save(_) => MenuSection::Saves,
            Selection::Quick => MenuSection::Quick,
            Selection::Generated => MenuSection::Generated,
            Selection::Random => MenuSection::Random,
            Selection::Nothing(section) => section,
        }
    }

    /// What a section shows first: its first entry, or its page.
    pub(super) fn first_in(&self, section: MenuSection) -> Selection {
        let first_level = |custom: bool| {
            self.entries
                .iter()
                .position(|entry| matches!(entry.source, LevelSource::Custom(_)) == custom)
                .map(Selection::Level)
        };
        let first = match section {
            MenuSection::Campaign => Some(self.campaign_page(0)),
            MenuSection::Custom => first_level(true),
            MenuSection::Quick => Some(Selection::Quick),
            MenuSection::Generated => Some(Selection::Generated),
            MenuSection::Random => Some(Selection::Random),
            MenuSection::Editor => Some(Selection::Editor),
            MenuSection::Network => Some(Selection::Network),
            MenuSection::Replays => (!self.replays.is_empty()).then_some(Selection::Replay(0)),
            MenuSection::Saves => (!self.saves.is_empty()).then_some(Selection::Save(0)),
        };
        first.unwrap_or(Selection::Nothing(section))
    }

    /// A campaign's page opens on the mission to play next, or its first once it is finished.
    pub(super) fn campaign_page(&self, campaign: usize) -> Selection {
        let mission = self
            .campaigns
            .get(campaign)
            .and_then(|c| c.next_to_play(&self.completed_missions))
            .unwrap_or(0);
        Selection::Mission { campaign, mission }
    }

    /// The campaign played last and its next mission, while it has one.
    pub(super) fn campaign_to_continue(&self, last: &str) -> Option<(usize, usize)> {
        let campaign = self.campaigns.iter().position(|c| c.key == last)?;
        let mission = self.campaigns[campaign].next_to_play(&self.completed_missions)?;
        Some((campaign, mission))
    }

    pub(super) fn loadable(&self, slot: usize) -> Option<&SaveSummary> {
        let game = self.saves.iter().find(|game| game.slot == slot)?;
        game.contents.as_ref().ok()
    }

    pub(super) fn open_group(&mut self, group: MenuGroup) {
        self.screen = Screen::Group(group);
        self.selection = self.first_in(group.sections()[0]);
        self.message = None;
        self.needs_new_screen = true;
    }

    /// The quick battle page with the age already chosen.
    pub(super) fn open_quick_battle_in(&mut self, era: Era) {
        self.quick_era = EraChoice::Fixed(era);
        self.open_group(MenuGroup::Skirmish);
        self.selection = Selection::Quick;
    }

    pub(super) fn show_hub(&mut self) {
        self.screen = Screen::Hub;
        self.message = None;
        self.needs_new_screen = true;
    }

    /// Opens a section by its English name, for capture runs.
    pub fn open_section_named(&mut self, name: &str) {
        let section = match name {
            "campaign" => MenuSection::Campaign,
            "custom" => MenuSection::Custom,
            "quick" => MenuSection::Quick,
            "generator" => MenuSection::Generated,
            "random" => MenuSection::Random,
            "editor" => MenuSection::Editor,
            "network" => MenuSection::Network,
            "replays" => MenuSection::Replays,
            "saves" => MenuSection::Saves,
            _ => return,
        };
        let group = MenuGroup::holding(section);
        if self.screen != Screen::Group(group) {
            self.screen = Screen::Group(group);
            self.needs_new_screen = true;
        }
        if self.section() != section || matches!(self.selection, Selection::Nothing(_)) {
            self.selection = self.first_in(section);
            self.needs_rebuild = true;
        }
    }

    /// The level whose map the page shows, if it has one.
    fn previewed_level(&self) -> Option<LevelDefinition> {
        match self.selection {
            Selection::Level(index) => Some(self.entries[index].level.clone()),
            Selection::Mission { campaign, mission } => {
                Some(self.campaigns[campaign].mission_at(mission, self.campaign_difficulty))
            }
            Selection::Save(index) => {
                let save = self.saves[index].contents.as_ref().ok()?;
                Some(save.level.clone())
            }
            Selection::Random => Some(self.random_level()),
            Selection::Generated => Some(self.generated_mission()),
            Selection::Editor => Some(self.options.to_level()),
            Selection::Network
            | Selection::Replay(_)
            | Selection::Quick
            | Selection::Nothing(_) => None,
        }
    }

    pub(super) fn update_preview(
        &mut self,
        images: &mut Assets<Image>,
        player_color: Option<Color>,
    ) -> Option<Handle<Image>> {
        let level = self.previewed_level()?;
        let current = self
            .preview
            .as_ref()
            .filter(|(shown, color, _)| *shown == level && *color == player_color)
            .map(|(_, _, image)| image.clone());
        Some(current.unwrap_or_else(|| {
            let image = images.add(map_preview(&level, player_color));
            self.preview = Some((level, player_color, image.clone()));
            image
        }))
    }

    pub(super) fn random_level(&self) -> LevelDefinition {
        random_battle::generate(&self.random, self.random_seed)
    }

    pub(super) fn generated_mission(&self) -> LevelDefinition {
        generate_mission(
            self.random_seed,
            self.quick_faction,
            self.quick_difficulty,
            self.quick_era,
        )
    }

    /// The selected custom level and its file, or else the battle on the editor page, which has no file yet.
    pub(super) fn level_to_edit(&self) -> (LevelDefinition, Option<std::path::PathBuf>) {
        let Selection::Level(index) = self.selection else {
            return (self.level_on_page(), None);
        };
        let entry = &self.entries[index];
        let file = match &entry.source {
            LevelSource::Custom(path) => Some(path.clone()),
            LevelSource::Campaign(_) | LevelSource::Skirmish => None,
        };
        (entry.level.clone(), file)
    }

    /// The battle the editor-like pages describe right now.
    pub(super) fn level_on_page(&self) -> LevelDefinition {
        match self.selection {
            Selection::Random => self.random_level(),
            Selection::Generated => self.generated_mission(),
            _ => self.options.to_level(),
        }
    }

    pub fn show_network_page(&mut self) {
        if self.screen != Screen::Group(MenuGroup::Multiplayer) {
            self.screen = Screen::Group(MenuGroup::Multiplayer);
            self.needs_new_screen = true;
        }
        if self.selection != Selection::Network {
            self.selection = Selection::Network;
            self.needs_rebuild = true;
        }
    }
}
