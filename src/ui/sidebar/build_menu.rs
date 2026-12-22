use super::*;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};

pub(super) const TILE: Color = Color::srgb(0.13, 0.15, 0.17);
pub(super) const TILE_HOVERED: Color = Color::srgb(0.18, 0.21, 0.24);
pub(super) const TILE_READY: Color = Color::srgb(0.12, 0.30, 0.16);
/// What cannot be built yet keeps its shape, greyed, so the player learns what is to come.
const LOCKED_ICON: Color = Color::srgba(0.55, 0.62, 0.70, 0.55);
pub(super) const SHADE: Color = Color::srgba(0.0, 0.0, 0.0, 0.62);
pub(super) const TILE_WIDTH: f32 = 88.0;
pub(super) const TILE_ICON_SIZE: f32 = 42.0;
pub(super) const SMALLEST_TILE_ICON: f32 = 20.0;
const GRID_SCROLL_LINE: f32 = 40.0;
pub(super) const TOOLTIP_WIDTH: f32 = 300.0;
const TILES_PER_ROW: usize = 3;
const TOP_TIER_STRIPE: f32 = 3.0;
pub(super) const SHIFT_CLICK_BATCH: u32 = 5;

#[derive(Resource)]
pub struct ActiveTab(pub(super) Lane);

#[derive(Component)]
pub struct BuildTile(BuildItem);

#[derive(Component)]
pub struct TileShade(BuildItem);

#[derive(Component)]
pub struct TileBadge(BuildItem);

#[derive(Component)]
pub struct TileIcon(BuildItem);

#[derive(Component)]
pub struct TileName(BuildItem);

/// The price, or what must stand before the item can be built.
#[derive(Component)]
pub struct TilePrice(BuildItem);

/// The little padlock on what cannot be built yet.
#[derive(Component)]
pub struct TileLock(BuildItem);

#[derive(Component)]
pub struct TabButton(Lane);

pub(super) fn lane_items(lane: Lane, faction: Faction) -> Vec<BuildItem> {
    let items = match lane {
        Lane::Structures => BuildingKind::CONSTRUCTIBLE
            .map(BuildItem::Structure)
            .to_vec(),
        Lane::Infantry => UnitKind::INFANTRY.map(BuildItem::Unit).to_vec(),
        Lane::Vehicles => UnitKind::VEHICLES.map(BuildItem::Unit).to_vec(),
        Lane::Research => Upgrade::ALL.map(BuildItem::Research).to_vec(),
    };
    items
        .into_iter()
        .filter(|item| item.available_to(faction))
        .collect()
}

pub(super) fn lane_title(lane: Lane) -> &'static str {
    match lane {
        Lane::Structures => tr("BASE"),
        Lane::Infantry => tr("INFANTRY"),
        Lane::Vehicles => tr("VEHICLES"),
        Lane::Research => tr("RESEARCH"),
    }
}

pub(super) fn spawn_tabs(sidebar: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    sidebar
        .spawn(Node {
            column_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|tabs| {
            for lane in Lane::ALL {
                tabs.spawn((
                    Hovered::default(),
                    TabButton(lane),
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(30.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(TILE),
                    BorderColor::all(FRAME),
                ))
                .with_children(|tab| {
                    tab.spawn(fonts.heading(lane_title(lane), 15.0, TEXT_MAIN));
                })
                .observe(select_tab);
            }
        });
}

/// The tiles of the open tab, in whatever height the panels around them leave.
#[derive(Component)]
pub struct BuildGrid;

/// The largest icon with which `rows` rows of tiles fit into `room`, given how high they are with icons of
/// `icon` now.
pub(super) fn fitting_icon(room: f32, content: f32, rows: f32, icon: f32) -> f32 {
    let besides_icons = content - rows * icon;
    ((room - besides_icons) / rows)
        .floor()
        .clamp(SMALLEST_TILE_ICON, TILE_ICON_SIZE)
}

/// Shrinks the tiles' icons until the open tab fits above the selection panel; on a window too low even for
/// the smallest ones the wheel scrolls the grid.
pub fn fit_build_grid(
    mut wheel: MessageReader<MouseWheel>,
    cursor: Res<crate::view::camera::Cursor>,
    mut grids: Query<(&ComputedNode, &mut ScrollPosition, &Children), With<BuildGrid>>,
    tiles: Query<&Node, (With<BuildTile>, Without<TileIcon>)>,
    mut icons: Query<&mut Node, With<TileIcon>>,
) {
    let scrolled: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y * GRID_SCROLL_LINE,
            MouseScrollUnit::Pixel => event.y,
        })
        .sum();
    let Ok((grid, mut position, children)) = grids.single_mut() else {
        return;
    };
    let shown = children
        .iter()
        .filter_map(|tile| tiles.get(tile).ok())
        .filter(|tile| tile.display != Display::None)
        .count();
    let icon_now = icons.iter().next().map(|icon| icon.height);
    let (Some(Val::Px(icon)), true) = (icon_now, shown > 0) else {
        return;
    };
    let to_logical = grid.inverse_scale_factor();
    let (room, content) = (
        grid.size().y * to_logical,
        grid.content_size().y * to_logical,
    );
    if room <= 0.0 {
        return;
    }
    let rows = shown.div_ceil(TILES_PER_ROW) as f32;
    let fitting = Val::Px(fitting_icon(room, content, rows, icon));
    for mut icon in &mut icons {
        set_field(&mut icon, |icon| &mut icon.width, fitting);
        set_field(&mut icon, |icon| &mut icon.height, fitting);
    }
    let furthest = (content - room).max(0.0);
    let moved = if cursor.over_interface { scrolled } else { 0.0 };
    let scroll = (position.y - moved).clamp(0.0, furthest);
    if position.y != scroll {
        position.y = scroll;
    }
}

pub(super) fn spawn_build_grid(
    sidebar: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    faction: Faction,
) {
    sidebar
        .spawn((
            BuildGrid,
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                min_height: Val::Px(0.0),
                align_content: AlignContent::FlexStart,
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .with_children(|grid| {
            for item in Lane::ALL
                .into_iter()
                .flat_map(|lane| lane_items(lane, faction))
            {
                spawn_build_tile(grid, fonts, asset_server, item);
            }
        });
}

pub(super) fn spawn_build_tile(
    grid: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    item: BuildItem,
) {
    grid.spawn((
        Hovered::default(),
        BuildTile(item),
        Node {
            width: Val::Px(TILE_WIDTH),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(3.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(TILE),
        BorderColor::all(FRAME),
    ))
    .with_children(|tile| {
        if let BuildItem::Unit(kind) = item
            && kind.needs_tech_center()
        {
            tile.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Px(TOP_TIER_STRIPE),
                    ..default()
                },
                BackgroundColor(ACCENT),
                Pickable::IGNORE,
            ));
        }
        tile.spawn((
            TileIcon(item),
            ImageNode::new(asset_server.load(icon_path(item, Era::default()))),
            Node {
                width: Val::Px(TILE_ICON_SIZE),
                height: Val::Px(TILE_ICON_SIZE),
                ..default()
            },
        ));
        tile.spawn((
            TileName(item),
            fonts.heading(item.name(Era::default()), 12.0, TEXT_MAIN),
            TextLayout::justify(Justify::Center),
        ));
        tile.spawn((
            TilePrice(item),
            fonts.heading(format!("${}", item.cost()), 12.0, ACCENT),
            TextLayout::justify(Justify::Center),
            Node {
                margin: UiRect::top(Val::Auto),
                ..default()
            },
        ));
        tile.spawn((
            TileShade(item),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(0.0),
                ..default()
            },
            BackgroundColor(SHADE),
        ));
        tile.spawn((
            TileBadge(item),
            fonts.heading("", 12.0, GOOD),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(2.0),
                right: Val::Px(4.0),
                ..default()
            },
        ));
        spawn_padlock(tile, item);
    })
    .observe(click_build_tile);
}

fn spawn_padlock(tile: &mut ChildSpawnerCommands, item: BuildItem) {
    tile.spawn((
        TileLock(item),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(5.0),
            right: Val::Px(6.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            display: Display::None,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|lock| {
        lock.spawn((
            Node {
                width: Val::Px(8.0),
                height: Val::Px(6.0),
                border: UiRect {
                    bottom: Val::Px(0.0),
                    ..UiRect::all(Val::Px(1.5))
                },
                border_radius: BorderRadius::top(Val::Px(4.0)),
                ..default()
            },
            BorderColor::all(TEXT_DIM),
            Pickable::IGNORE,
        ));
        lock.spawn((
            Node {
                width: Val::Px(12.0),
                height: Val::Px(8.0),
                border_radius: BorderRadius::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(TEXT_DIM),
            Pickable::IGNORE,
        ));
    });
}

#[derive(Component)]
pub struct BuildTooltip;

#[derive(Component)]
pub struct BuildTooltipTitle;

#[derive(Component)]
pub struct BuildTooltipBody;

pub(super) fn spawn_build_tooltip(commands: &mut Commands, fonts: &UiFonts) {
    commands
        .spawn((
            BuildTooltip,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(SIDEBAR_WIDTH + 8.0),
                width: Val::Px(TOOLTIP_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL.with_alpha(0.95)),
            BorderColor::all(FRAME_BRIGHT),
            Pickable::IGNORE,
            GlobalZIndex(10),
        ))
        .with_children(|tooltip| {
            tooltip.spawn((
                BuildTooltipTitle,
                fonts.heading("", 18.0, ACCENT),
                Pickable::IGNORE,
            ));
            tooltip.spawn((
                BuildTooltipBody,
                fonts.text("", 15.0, TEXT_MAIN),
                Pickable::IGNORE,
            ));
        });
}

/// A build tile under the pointer is described in a box beside the sidebar, level with the pointer.
pub fn refresh_build_tooltip(
    local: Res<LocalTeam>,
    cursor: Res<crate::view::camera::Cursor>,
    production: Res<Production>,
    buildings: Query<(&Building, &Team)>,
    hovered_tiles: Query<(&Hovered, &BuildTile)>,
    mut tooltips: Query<&mut Node, With<BuildTooltip>>,
    mut title: Query<&mut Text, (With<BuildTooltipTitle>, Without<BuildTooltipBody>)>,
    mut body: Query<&mut Text, (With<BuildTooltipBody>, Without<BuildTooltipTitle>)>,
) {
    let Ok(mut node) = tooltips.single_mut() else {
        return;
    };
    let hovered = hovered_tiles
        .iter()
        .find(|(hovered, _)| hovered.get())
        .map(|(_, tile)| tile.0);
    let (Some(item), Some(screen)) = (hovered, cursor.screen) else {
        set_field(&mut node, |node| &mut node.display, Display::None);
        return;
    };
    let owned = owned_building_kinds(&buildings, local.0);
    let (heading, details) = describe_item(item, &owned, &production, local.0);
    if let Ok(mut title) = title.single_mut() {
        title.set_if_neq(Text(heading));
    }
    if let Ok(mut body) = body.single_mut() {
        body.set_if_neq(Text(details));
    }
    set_field(&mut node, |node| &mut node.display, Display::Flex);
    set_field(
        &mut node,
        |node| &mut node.top,
        Val::Px((screen.y - 30.0).max(8.0)),
    );
}

pub(super) fn select_tab(
    click: On<PointerClick>,
    tabs: Query<&TabButton>,
    mut active: ResMut<ActiveTab>,
) {
    if let Ok(tab) = tabs.get(click.entity) {
        active.0 = tab.0;
    }
}

pub(super) fn click_build_tile(
    mut click: On<PointerClick>,
    mut cues: MessageWriter<SoundCue>,
    mut issuer: CommandIssuer,
    keys: Res<ButtonInput<KeyCode>>,
    tiles: Query<&BuildTile>,
    production: Res<Production>,
    mut placement: ResMut<Placement>,
    mut notifications: ResMut<Notifications>,
    outcome: Res<GameOutcome>,
    buildings: Query<(&Building, &Team)>,
) {
    let Ok(&BuildTile(item)) = tiles.get(click.entity) else {
        return;
    };
    click.propagate(false);
    if *outcome != GameOutcome::Ongoing {
        return;
    }
    let team = issuer.team();
    if click.button == PointerButton::Secondary {
        issuer.issue(PlayerCommand::Cancel { item });
        if let BuildItem::Structure(kind) = item
            && placement.active == Some(kind)
        {
            placement.active = None;
        }
        return;
    }
    if click.button != PointerButton::Primary {
        return;
    }
    let owned = owned_building_kinds(&buildings, team);
    if let BuildItem::Structure(kind) = item
        && production.lane(team, item.lane()).ready == Some(kind)
    {
        placement.active = Some(kind);
        return;
    }
    if let BuildItem::Structure(kind) = item
        && kind.is_wall()
    {
        let refusal = if !production.allows(team, item) {
            Some(EnqueueRefusal::NotInMission.message())
        } else {
            item.missing_requirement(&owned)
                .map(|missing| tr_fmt("Requires {}", &[&tr(missing.name_in(production.era()))]))
        };
        match refusal {
            Some(message) => {
                notifications.push(message);
                cues.write(SoundCue::interface(Sound::UiError));
            }
            None => placement.active = Some(kind),
        }
        return;
    }
    if let Some(missing) = item.missing_requirement(&owned) {
        notifications.push(tr_fmt(
            "Requires {}",
            &[&tr(missing.name_in(production.era()))],
        ));
        return;
    }
    let batch = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        SHIFT_CLICK_BATCH
    } else {
        1
    };
    issuer.issue(PlayerCommand::Enqueue {
        item,
        copies: batch,
    });
}

pub(super) enum TileState {
    NotInMission,
    Locked,
    Ready,
    Building { fraction: f32, queued: usize },
    Queued(usize),
    Unaffordable,
    Available,
    Researched,
}

pub(super) fn tile_state(
    item: BuildItem,
    production: &Production,
    owned: &[BuildingKind],
    credits: i32,
    team: Team,
) -> TileState {
    if !production.allows(team, item) {
        return TileState::NotInMission;
    }
    if let BuildItem::Research(upgrade) = item
        && production.has_researched(team, upgrade)
    {
        return TileState::Researched;
    }
    if item.missing_requirement(owned).is_some() {
        return TileState::Locked;
    }
    let lane = production.lane(team, item.lane());
    if let BuildItem::Structure(kind) = item
        && lane.ready == Some(kind)
    {
        return TileState::Ready;
    }
    let queued = lane.queue.iter().filter(|&&q| q == item).count();
    if lane.queue.front() == Some(&item) {
        return TileState::Building {
            fraction: lane.progress_fraction(),
            queued,
        };
    }
    if queued > 0 {
        return TileState::Queued(queued);
    }
    if credits < item.cost() {
        return TileState::Unaffordable;
    }
    TileState::Available
}

pub fn refresh_build_tiles(
    asset_server: Res<AssetServer>,
    mut icons_drawn_for: Local<Option<Era>>,
    local: Res<LocalTeam>,
    time: Res<Time>,
    active: Res<ActiveTab>,
    production: Res<Production>,
    economies: Res<Economies>,
    buildings: Query<(&Building, &Team)>,
    mut tiles: Query<(
        &BuildTile,
        &Hovered,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut shades: Query<(&TileShade, &mut Node), Without<BuildTile>>,
    mut badges: Query<(&TileBadge, &mut Text, &mut TextColor)>,
    mut icons: Query<(&TileIcon, &mut ImageNode)>,
    mut names: Query<(&TileName, &mut Text), Without<TileBadge>>,
    (mut prices, mut locks): (
        Query<(&TilePrice, &mut Text, &mut TextColor), (Without<TileBadge>, Without<TileName>)>,
        Query<(&TileLock, &mut Node), (Without<BuildTile>, Without<TileShade>)>,
    ),
    fresh_tiles: Query<(), Or<(Added<TileName>, Added<TileIcon>)>>,
    mut tabs: Query<
        (&TabButton, &Hovered, &mut BackgroundColor, &mut BorderColor),
        Without<BuildTile>,
    >,
) {
    let owned = owned_building_kinds(&buildings, local.0);
    let credits = economies.of(local.0).credits;
    let team = local.0;
    let state_of = |item| tile_state(item, &production, &owned, credits, team);
    let pulse = (time.elapsed_secs() * 5.0).sin() * 0.5 + 0.5;

    for (tile, hovered, mut node, mut background, mut border) in &mut tiles {
        let display = if tile.0.lane() == active.0 && tile.0.belongs_to(production.era()) {
            Display::Flex
        } else {
            Display::None
        };
        set_field(&mut node, |node| &mut node.display, display);
        let hovered = hovered.get();
        let ready = matches!(state_of(tile.0), TileState::Ready);
        background.set_if_neq(BackgroundColor(match (ready, hovered) {
            (true, _) => TILE_READY,
            (false, true) => TILE_HOVERED,
            (false, false) => TILE,
        }));
        border.set_if_neq(BorderColor::all(if ready {
            GOOD.mix(&TEXT_MAIN, pulse * 0.5)
        } else if hovered {
            ACCENT
        } else {
            FRAME
        }));
    }
    for (shade, mut node) in &mut shades {
        let covered = match state_of(shade.0) {
            TileState::Unaffordable => 1.0,
            TileState::Building { fraction, .. } => 1.0 - fraction,
            _ => 0.0,
        };
        set_field(
            &mut node,
            |node| &mut node.height,
            Val::Percent(covered * 100.0),
        );
    }
    for (badge, mut text, mut color) in &mut badges {
        let (label, tint) = match state_of(badge.0) {
            TileState::Ready => (tr("READY").to_string(), GOOD),
            TileState::Building { fraction, queued } if queued > 1 => (
                format!("{}%  x{queued}", (fraction * 100.0) as u32),
                TEXT_MAIN,
            ),
            TileState::Building { fraction, .. } => {
                (format!("{}%", (fraction * 100.0) as u32), TEXT_MAIN)
            }
            TileState::Queued(count) => (format!("x{count}"), TEXT_MAIN),
            TileState::NotInMission => (tr("N/A").to_string(), TEXT_DIM),
            TileState::Researched => (tr("RESEARCHED").to_string(), GOOD),
            TileState::Locked | TileState::Unaffordable | TileState::Available => {
                (String::new(), TEXT_MAIN)
            }
        };
        text.set_if_neq(Text(label));
        color.set_if_neq(TextColor(tint));
    }
    let era = production.era();
    for (price, mut text, mut color) in &mut prices {
        let missing = matches!(state_of(price.0), TileState::Locked)
            .then(|| price.0.missing_requirement(&owned))
            .flatten();
        let (label, tint) = match missing {
            Some(kind) => (tr(kind.name_in(era)).to_string(), TEXT_DIM),
            None => (format!("${}", price.0.cost()), ACCENT),
        };
        text.set_if_neq(Text(label));
        color.set_if_neq(TextColor(tint));
    }
    for (lock, mut node) in &mut locks {
        let display = if matches!(state_of(lock.0), TileState::Locked) {
            Display::Flex
        } else {
            Display::None
        };
        set_field(&mut node, |node| &mut node.display, display);
    }
    let redraw_icons = icons_drawn_for.replace(era) != Some(era) || !fresh_tiles.is_empty();
    if redraw_icons {
        for (name, mut text) in &mut names {
            text.0 = name.0.name(era).to_string();
        }
    }
    for (icon, mut image) in &mut icons {
        if redraw_icons {
            image.image = asset_server.load(icon_path(icon.0, era));
        }
        let locked = matches!(
            state_of(icon.0),
            TileState::Locked | TileState::NotInMission
        );
        image.color = if locked { LOCKED_ICON } else { Color::WHITE };
    }
    for (tab, hovered, mut background, mut border) in &mut tabs {
        let has_ready = lane_items(tab.0, production.faction_of(team))
            .into_iter()
            .any(|item| matches!(state_of(item), TileState::Ready));
        let selected = tab.0 == active.0;
        background.0 = if selected {
            PANEL_RAISED
        } else if hovered.get() {
            TILE_HOVERED
        } else {
            TILE
        };
        *border = BorderColor::all(if has_ready {
            GOOD.mix(&TEXT_MAIN, pulse * 0.5)
        } else if selected {
            ACCENT
        } else {
            FRAME
        });
    }
}

fn armor_class_name(armor: ArmorClass) -> &'static str {
    match armor {
        ArmorClass::Infantry => tr("infantry"),
        ArmorClass::Vehicle => tr("vehicles"),
        ArmorClass::Structure => tr("structures"),
        ArmorClass::Aircraft => tr("aircraft"),
    }
}

fn armor_class_list(classes: &[ArmorClass]) -> String {
    classes
        .iter()
        .map(|&armor| armor_class_name(armor))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a unit's weapon is good for and what sets it apart, one line each, each starting on a new line.
pub(super) fn unit_capabilities(kind: UnitKind) -> String {
    let mut lines = Vec::new();
    if let Some(weapon) = kind.spec().weapon {
        lines.push(tr_fmt(
            "Good against: {}",
            &[&armor_class_list(&weapon.strong_against())],
        ));
        let blind_spots = weapon.cannot_hit();
        if !blind_spots.is_empty() {
            lines.push(tr_fmt("Cannot hit: {}", &[&armor_class_list(&blind_spots)]));
        }
        lines.push(tr_fmt("Range {} m", &[&format!("{:.0}", weapon.range)]));
    }
    if kind.hides_when_still() {
        lines.push(tr("Hides when it keeps still").to_string());
    }
    if kind.flies() {
        lines.push(tr("Flies over walls and armour").to_string());
    }
    lines.iter().map(|line| format!("\n{line}")).collect()
}

pub(super) fn describe_item(
    item: BuildItem,
    owned: &[BuildingKind],
    production: &Production,
    team: Team,
) -> (String, String) {
    let (role, build_secs, extra) = match item.product().unwrap_or(item) {
        BuildItem::Structure(kind) => {
            let spec = kind.spec();
            let power = if spec.power >= 0 {
                tr_fmt("+{} power", &[&spec.power])
            } else {
                tr_fmt("{} power", &[&spec.power])
            };
            (tr(spec.role), spec.build_secs, power)
        }
        BuildItem::Unit(kind) => {
            let spec = kind.spec();
            (
                spec.role,
                spec.build_secs,
                format!("{:.0} HP{}", spec.max_health, unit_capabilities(kind)),
            )
        }
        BuildItem::Research(upgrade) => {
            let spec = upgrade.spec();
            let status = if production.has_researched(team, upgrade) {
                tr("researched").to_string()
            } else {
                String::new()
            };
            (spec.role, spec.research_secs, status)
        }
        BuildItem::Promotion { .. } | BuildItem::Fortification { .. } => {
            unreachable!("a promotion describes what it makes")
        }
    };
    let requirement = if !production.allows(team, item) {
        "\nNot available in this mission".to_string()
    } else {
        item.missing_requirement(owned)
            .map(|missing| {
                let name = tr(missing.name_in(production.era()));
                format!("\n{}", tr_fmt("Requires {}", &[&name]))
            })
            .unwrap_or_default()
    };
    let built_at = match item {
        BuildItem::Unit(kind) => format!(
            "\n{}",
            tr_fmt(
                "Built at {}",
                &[&tr(kind.spec().producer.name_in(production.era()))]
            )
        ),
        _ => String::new(),
    };
    (
        format!("{}  ${}", item.name(production.era()), item.cost()),
        tr_fmt(
            "{}\n{}s build, {}{}",
            &[
                &role,
                &format!("{build_secs:.0}"),
                &extra,
                &format!("{requirement}{built_at}"),
            ],
        ),
    )
}
