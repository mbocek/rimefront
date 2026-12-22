use super::*;

/// A line of the feed for news of that urgency, counted from the top.
#[derive(Component)]
pub struct NotificationLine(Urgency, usize);

const NOTIFICATION_LINES: usize = 4;
/// Above the controls hint and the chat line.
const ROUTINE_FEED_BOTTOM: f32 = 64.0;

#[derive(Component)]
pub struct ObjectiveText;

#[derive(Component)]
pub struct MatchTimeText;

/// How long until a world's age turns; empty outside a world with ages.
#[derive(Component)]
pub struct AgeCountdownText;

/// In its last day an age's countdown turns into a warning.
const AGE_ENDING_SECS: u64 = 24 * 3600;

pub(super) fn spawn_objective(sidebar: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    sidebar
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                row_gap: Val::Px(1.0),
                border: UiRect::left(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PANEL_RAISED),
            BorderColor::all(ACCENT),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn(fonts.heading(tr("OBJECTIVE"), FINE, TEXT_DIM));
                    header.spawn((MatchTimeText, fonts.heading("0:00", FINE, TEXT_DIM)));
                });
            panel.spawn((ObjectiveText, fonts.text("", BODY, TEXT_MAIN)));
            panel.spawn((AgeCountdownText, fonts.text("", FINE, TEXT_DIM)));
        });
}

pub fn refresh_age_countdown(
    clock: Res<MatchClock>,
    level: Res<ActiveLevel>,
    mut lines: Query<(&mut Text, &mut TextColor), With<AgeCountdownText>>,
) {
    let tick = (clock.elapsed_secs / crate::SIMULATION_TICK.as_secs_f32()) as u64;
    let countdown = level.0.ages.and_then(|ages| {
        let turn = ages.next_turn_after(tick)?;
        let next = level.0.era.next_playable()?;
        let secs_left = (turn - tick) * crate::SIMULATION_TICK.as_millis() as u64 / 1000;
        Some((next, secs_left))
    });
    let (shown, color) = match countdown {
        None => (String::new(), TEXT_DIM),
        Some((next, secs_left)) => (
            tr_fmt("{} in {}", &[&next.label(), &time_left(secs_left)]),
            if secs_left < AGE_ENDING_SECS {
                WARNING
            } else {
                TEXT_DIM
            },
        ),
    };
    for (mut text, mut text_color) in &mut lines {
        if text.0 != shown {
            text.0 = shown.clone();
        }
        text_color.set_if_neq(TextColor(color));
    }
}

fn time_left(secs: u64) -> String {
    let (days, hours, minutes) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    match days {
        0 => format!("{hours}:{minutes:02}:{:02}", secs % 60),
        _ => tr_fmt("{} d {}:{}", &[&days, &hours, &format!("{minutes:02}")]),
    }
}

pub(super) fn spawn_notification_feed(commands: &mut Commands, fonts: &UiFonts) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Px(0.0),
                right: Val::Px(SIDEBAR_WIDTH),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|feed| spawn_notification_lines(feed, fonts, Urgency::Pressing, TITLE));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(ROUTINE_FEED_BOTTOM),
                left: Val::Px(12.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(2.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|feed| spawn_notification_lines(feed, fonts, Urgency::Routine, BODY));
}

fn spawn_notification_lines(
    feed: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    urgency: Urgency,
    size: f32,
) {
    for index in 0..NOTIFICATION_LINES {
        feed.spawn((
            NotificationLine(urgency, index),
            fonts.heading("", size, TEXT_MAIN),
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL),
            Pickable::IGNORE,
        ));
    }
}

pub fn announce_mission_messages(
    mut messages: MessageReader<MissionMessage>,
    mut notifications: ResMut<Notifications>,
) {
    for message in messages.read() {
        notifications.push_mission_message(tr_owned(&message.0));
    }
}

pub fn refresh_notifications(
    notifications: Res<Notifications>,
    mut lines: Query<(
        &NotificationLine,
        &mut Text,
        &mut TextColor,
        &mut BackgroundColor,
        &mut Node,
    )>,
) {
    for (&NotificationLine(urgency, index), mut text, mut color, mut background, mut node) in
        &mut lines
    {
        let line = notifications.visible_of(urgency).nth(index);
        let display = if line.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        set_field(&mut node, |node| &mut node.display, display);
        match line {
            Some((message, opacity)) => {
                let tint = match urgency {
                    Urgency::Pressing => ACCENT,
                    Urgency::Routine => TEXT_MAIN,
                };
                background.set_if_neq(BackgroundColor(PANEL.with_alpha(0.75 * opacity)));
                if text.0 != message {
                    text.0 = message.to_string();
                }
                color.set_if_neq(TextColor(tint.with_alpha(opacity)));
            }
            None => {
                if !text.0.is_empty() {
                    text.0.clear();
                }
            }
        }
    }
}

pub fn refresh_objective(
    local: Res<LocalTeam>,
    level: Res<ActiveLevel>,
    clock: Res<MatchClock>,
    economies: Res<Economies>,
    mut lines: Query<&mut Text, With<ObjectiveText>>,
) {
    let status = objective_status(&level, &clock, &economies, local.0);
    for mut text in &mut lines {
        if text.0 != status {
            text.0 = status.clone();
        }
    }
}

pub fn refresh_match_time(
    clock: Res<MatchClock>,
    level: Res<ActiveLevel>,
    weather: Option<Res<WeatherCycle>>,
    mut lines: Query<&mut Text, (With<MatchTimeText>, Without<ObjectiveText>)>,
) {
    let raining = weather.is_some_and(|weather| weather.now.rainfall > RAINING);
    let time = match_time(clock.elapsed_secs);
    let shown = match (raining, level.0.season) {
        (false, _) => time,
        (true, Season::Summer) => format!("{}  ·  {time}", tr("Rain")),
        (true, Season::Autumn | Season::Spring) => format!("{}  ·  {time}", tr("Rain, mud")),
        (true, Season::Winter) => format!("{}  ·  {time}", tr("Snow")),
    };
    for mut text in &mut lines {
        if text.0 != shown {
            text.0 = shown.clone();
        }
    }
}

pub(super) fn match_time(elapsed_secs: f32) -> String {
    let total = elapsed_secs.max(0.0) as u32;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
