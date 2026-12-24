use std::time::Duration;

use super::{WorldHost, ticks_in};
use rimefront_sim::sim::alliances::AllianceOffers;
use rimefront_sim::sim::catalog::{Diplomacy, Team};
use rimefront_sim::sim::eras::Era;
use rimefront_sim::sim::notifications::{News, SideNews};
use rimefront_sim::sim::player_commands::PlayerCommand;

/// A player who was in the world this recently counts towards the size alliances may grow to.
const ACTIVE_WITHIN: Duration = Duration::from_secs(7 * 24 * 3600);

impl WorldHost {
    /// An offer of alliance goes through unless the finale has begun or the alliance would grow past the
    /// world's limit; the one who offered is told why not.
    pub(super) fn alliance_allowed(&mut self, team: Team, command: &PlayerCommand) -> bool {
        let PlayerCommand::OfferAlliance { to } = *command else {
            return true;
        };
        let world = self.app.world();
        let diplomacy = world.resource::<Diplomacy>();
        if !diplomacy.hostile(team, to) {
            return true;
        }
        let refusal = if self.era() == Era::FINAL {
            Some(SideNews::AlliancesClosed)
        } else {
            let alliances = diplomacy.alliances();
            let camp = |side: Team| {
                alliances
                    .iter()
                    .find(|camp| camp.contains(&side))
                    .cloned()
                    .unwrap_or_else(|| vec![side])
            };
            let accepting = world
                .resource::<AllianceOffers>()
                .pairs()
                .contains(&(to, team));
            // Accepting joins the side to the camp of the one who offered; an offer, once accepted, the other
            // way round. Acceptances let through earlier in this step have not run yet.
            let grows = camp(if accepting { to } else { team });
            let anchor = grows.iter().copied().min().unwrap_or(team);
            let joining = self.joining_this_step.get(&anchor).copied().unwrap_or(0);
            let most = self.largest_alliance();
            if grows.len() + joining + 1 > most {
                Some(SideNews::AllianceTooLarge(most as u32))
            } else {
                if accepting {
                    *self.joining_this_step.entry(anchor).or_default() += 1;
                }
                None
            }
        };
        let Some(news) = refusal else {
            return true;
        };
        self.app.world_mut().write_message(News::to(team, news));
        false
    }

    /// A third of the players active in the last week, and never fewer than two.
    fn largest_alliance(&self) -> usize {
        let now = self.tick();
        let within = ticks_in(ACTIVE_WITHIN);
        let active = self
            .sides_of_players
            .values()
            .filter(|team| {
                self.away_since
                    .get(team)
                    .is_none_or(|&since| now - since <= within)
            })
            .count();
        active.div_ceil(3).max(2)
    }
}
