use super::*;

const AGE_ICON: f32 = 64.0;
const AGE_CARD_WIDTH: f32 = 134.0;
const AGE_CARD_GAP: f32 = 8.0;

/// The game model whose icon stands for the age.
fn age_icon(era: Era) -> &'static str {
    match era {
        Era::Antiquity => "war_elephant",
        Era::Gunpowder => "field_gun",
        Era::Industrial => "landship",
        Era::Modern => "tank",
        Era::Future => "hover_tank",
    }
}

/// The ages in the bottom right corner of the start screen; each opens a quick battle fought in it.
pub(super) fn spawn_ages_to_fight_in(
    hub: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
) {
    hub.spawn(Node {
        align_self: AlignSelf::FlexEnd,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|corner| {
        corner
            .spawn((
                Node {
                    align_self: AlignSelf::FlexStart,
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(HUB_IDLE),
            ))
            .with_children(|label| {
                label.spawn(fonts.heading(tr("FIGHT IN ANY AGE"), 16.0, ACCENT));
            });
        corner
            .spawn(Node {
                column_gap: Val::Px(AGE_CARD_GAP),
                ..default()
            })
            .with_children(|row| {
                for era in Era::playable() {
                    spawn_age_card(
                        row,
                        fonts,
                        asset_server,
                        EraChoice::Fixed(era),
                        MenuCommand::OpenQuickBattleIn(era),
                        false,
                    );
                }
            });
    });
}

pub(super) fn spawn_age_choice(
    panel: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    chosen: EraChoice,
) {
    panel
        .spawn(Node {
            column_gap: Val::Px(AGE_CARD_GAP),
            ..default()
        })
        .with_children(|row| {
            for era in EraChoice::all() {
                let command = MenuCommand::QuickEra(era);
                spawn_age_card(row, fonts, asset_server, era, command, era == chosen);
            }
        });
}

fn spawn_age_card(
    row: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asset_server: &AssetServer,
    era: EraChoice,
    command: MenuCommand,
    chosen: bool,
) {
    let color = if chosen { ACCENT } else { TEXT_MAIN };
    row.spawn((
        command,
        Hovered::default(),
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            padding: UiRect::all(Val::Px(4.0)),
            ..button_node(Val::Px(AGE_CARD_WIDTH))
        },
        BackgroundColor(BUTTON_IDLE),
        BorderColor::all(if chosen { ACCENT } else { FRAME }),
    ))
    .with_children(|card| {
        match era {
            EraChoice::Fixed(era) => {
                card.spawn((
                    ImageNode::new(asset_server.load(format!("icons/{}.png", age_icon(era)))),
                    Node {
                        width: Val::Px(AGE_ICON),
                        height: Val::Px(AGE_ICON),
                        ..default()
                    },
                ));
            }
            EraChoice::Random => {
                card.spawn(fonts.heading("?", 40.0, color));
            }
        }
        card.spawn(fonts.heading(era_choice_label(era), 16.0, color));
    })
    .observe(run_command);
}
