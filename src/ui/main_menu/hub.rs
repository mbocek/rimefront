use super::*;

const HUB_WIDTH: f32 = 520.0;
const HUB_GAP: f32 = 8.0;
const HUB_ICON: f32 = 60.0;
const HUB_EDGE: f32 = 4.0;
const HUB_PADDING: f32 = 16.0;

/// How far an entry's contents slide in under the pointer.
const HUB_SLIDE: f32 = 14.0;
const HUB_SLIDE_RATE: f32 = 14.0;
pub(super) const HUB_IDLE: Color = Color::srgba(0.065, 0.075, 0.085, 0.72);
pub(super) const HUB_HOVERED: Color = Color::srgba(0.17, 0.20, 0.23, 0.95);

#[derive(Component)]
pub struct HubTile(MenuGroup);

/// Any row of the start screen, highlighted when it continues a battle.
#[derive(Component)]
pub struct HubEntry {
    pub(super) highlighted: bool,
}

/// The start screen: battles to continue, an entry for each group and the settings down the left edge, and the
/// ages in the bottom right corner, so the scene shows between them.
pub(super) fn spawn_hub(
    body: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    saves: &[StoredGame],
    campaign_to_continue: Option<String>,
) {
    body.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|hub| {
        spawn_hub_entries(hub, fonts, asset_server, saves, campaign_to_continue);
        spawn_ages_to_fight_in(hub, fonts, asset_server);
    });
}

fn spawn_hub_entries(
    hub: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    saves: &[StoredGame],
    campaign_to_continue: Option<String>,
) {
    hub.spawn(Node {
        width: Val::Px(HUB_WIDTH),
        align_self: AlignSelf::FlexStart,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(HUB_GAP),
        margin: UiRect::top(Val::Px(12.0)),
        ..default()
    })
    .with_children(|hub| {
        let newest = saves
            .iter()
            .find_map(|game| Some((game.slot, game.contents.as_ref().ok()?)));
        let continues = [
            newest.map(|(slot, save)| {
                (
                    tr("CONTINUE"),
                    format!("{}  ·  {}", tr_owned(&save.level.name), save.age()),
                    MenuCommand::LoadGame(slot),
                )
            }),
            campaign_to_continue.map(|summary| {
                (
                    tr("CONTINUE CAMPAIGN"),
                    summary,
                    MenuCommand::ContinueCampaign,
                )
            }),
        ];
        for (title, summary, command) in continues.into_iter().flatten() {
            hub.spawn((
                command,
                HubEntry { highlighted: true },
                Hovered::default(),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    ..hub_entry_node()
                },
                BackgroundColor(PRIMARY),
                BorderColor::all(ACCENT),
            ))
            .with_children(|button| {
                button.spawn(fonts.heading(title, TITLE, TEXT_MAIN));
                button.spawn(fonts.text(summary, BODY, TEXT_MAIN));
            })
            .observe(run_command);
        }
        let shown = |group: &MenuGroup| *group != MenuGroup::Saves || !saves.is_empty();
        for group in MenuGroup::ALL.into_iter().filter(shown) {
            spawn_hub_entry(
                hub,
                fonts,
                asset_server.load(format!("icons/{}.png", group.icon())),
                (group.title(), group.blurb()),
            )
            .insert(HubTile(group))
            .observe(open_group);
        }
        spawn_hub_entry(
            hub,
            fonts,
            asset_server.load(format!("icons/{SETTINGS_ICON}.png")),
            (tr("SETTINGS"), tr("Graphics, sound, controls and gameplay")),
        )
        .insert(MenuCommand::OpenSettings)
        .observe(run_command);
    });
}

fn hub_entry_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(HUB_PADDING), Val::Px(6.0)),
        border: UiRect::left(Val::Px(HUB_EDGE)),
        ..button_node(Val::Percent(100.0))
    }
}

fn spawn_hub_entry<'a>(
    hub: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    icon: Handle<Image>,
    (title, blurb): (&str, &str),
) -> EntityCommands<'a> {
    let mut entry = hub.spawn((
        HubEntry { highlighted: false },
        Hovered::default(),
        Node {
            column_gap: Val::Px(16.0),
            ..hub_entry_node()
        },
        BackgroundColor(HUB_IDLE),
        BorderColor::all(FRAME),
    ));
    entry.with_children(|entry| {
        entry.spawn((
            ImageNode::new(icon),
            Node {
                width: Val::Px(HUB_ICON),
                height: Val::Px(HUB_ICON),
                flex_shrink: 0.0,
                ..default()
            },
        ));
        entry
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|words| {
                words.spawn(fonts.heading(title, TITLE, TEXT_MAIN));
                words.spawn(fonts.text(blurb, BODY, TEXT_SOFT));
            });
    });
    entry
}

pub(super) fn open_group(
    click: On<PointerClick>,
    tiles: Query<&HubTile>,
    mut menu: ResMut<MainMenu>,
) {
    if let Ok(tile) = tiles.get(click.entity) {
        menu.open_group(tile.0);
    }
}

/// The contents of the start screen's entry under the pointer slide in a little.
pub fn slide_hub_entries(
    time: Res<Time<Real>>,
    mut entries: Query<(&Hovered, &mut Node), With<HubEntry>>,
) {
    for (hovered, mut node) in &mut entries {
        let goal = HUB_PADDING + if hovered.get() { HUB_SLIDE } else { 0.0 };
        let Val::Px(mut padding) = node.padding.left else {
            continue;
        };
        if padding == goal {
            continue;
        }
        padding.smooth_nudge(&goal, HUB_SLIDE_RATE, time.delta_secs());
        if (padding - goal).abs() < 0.1 {
            padding = goal;
        }
        node.padding.left = Val::Px(padding);
    }
}
