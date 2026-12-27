//! What the player may have happen right now in a running game (ours), beside its rules
//! (`rules.rs`): places of another size, trains as new, time gone by, one rival more or less.

use crate::game::Game;
use crate::network::Serves;
use crate::producers::Owner;
use crate::stocks::SHARES;

impl Game {
    /// Make a city or an industry larger or smaller by a level; false when there is none such.
    pub fn resize(&mut self, p: usize, larger: bool) -> bool {
        let level = self.producers[p].level;
        let Some(to) = (if larger { Some(level + 1) } else { level.checked_sub(1) }) else { return false };
        self.producers[p].growth = 0.0;
        match self.producers[p].owner {
            Owner::City(c) => self.set_city_level(c, to),
            Owner::Industry(i) => {
                // by the way it grows and shrinks in the game, which knows its levels
                self.producers[p].add_growth(if larger { 1e4 } else { -1e4 }, 0);
                self.producers[p].growth = 0.0;
                self.world.industries[i].level = self.producers[p].level;
                self.resize_site(i);
            }
        }
        self.producers[p].level != level
    }

    /// As much of all it makes as it has room for.
    pub fn fill_store(&mut self, p: usize) {
        for r in self.producers[p].recipes.iter_mut().filter(|r| r.output.is_some()) {
            r.stock_out = r.stock_out.max(r.max);
        }
    }

    /// The trains of railroad `p` are as good as new.
    pub fn renew_trains(&mut self, p: usize) {
        self.trains.iter_mut().filter(|t| t.owner == p).for_each(|t| t.counter = 0);
    }

    /// Let `steps` go by, or fewer when the game is over; true while it goes on. Nobody is shown
    /// a newspaper of that time.
    pub fn skip(&mut self, steps: u32) -> bool {
        self.waiting = false;
        let (news, cues) = (self.news.len(), self.cues.len());
        for _ in 0..steps {
            if self.goals.over {
                break;
            }
            self.step();
        }
        self.news.truncate(news);
        self.mend_news();
        self.cues.truncate(cues);
        !self.goals.over
    }

    /// One more rival, whose depot stands in a city that nobody serves, or else wherever there is
    /// room. Gives its number.
    pub fn new_rival(&mut self) -> Option<usize> {
        let p = self.players.len();
        self.add_ai(1);
        if self.players.len() == p {
            return None;
        }
        let served = |c: usize| self.net.stations.iter().any(|s| s.serves == Serves::City(c));
        let mut homes: Vec<(bool, bool, usize)> =
            (0..self.world.cities.len()).map(|c| (served(c), self.world.cities[c].level == 0, c)).collect();
        // of those alike any one
        for k in (1..homes.len()).rev() {
            let to = self.rand_int(k as u32) as usize;
            homes.swap(k, to);
        }
        homes.sort_by_key(|h| (h.0, h.1));
        if homes.iter().any(|h| self.start_depot(p, h.2).is_ok()) {
            return Some(p);
        }
        self.players.pop();
        self.companies.pop();
        None
    }

    /// Rival `p` is gone with its trains, stations, track and patents. Its industries and its shares
    /// in others belong to nobody, and whoever has shares in it is paid for them.
    pub fn close_rival(&mut self, p: usize) {
        if p == 0 || self.players.get(p).is_none_or(|p| p.out) {
            return;
        }
        self.tear_down(p);
        self.producers.iter_mut().filter(|x| x.holder == Some(p)).for_each(|x| x.holder = None);
        self.events.held.retain(|h| h.owner != p || h.left == -1);
        let price = self.companies[p].sell_price();
        let shares = std::mem::take(&mut self.companies[p].held);
        for (who, n) in self.players.iter_mut().zip(shares) {
            who.cash += n as i64 * price;
        }
        self.companies[p].free = SHARES;
        for co in &mut self.companies {
            co.free += std::mem::take(&mut co.held[p]);
        }
        let gone = &mut self.players[p];
        (gone.cash, gone.capital, gone.out) = (0, 0, true);
        self.pending_takeover = self.pending_takeover.filter(|&c| c != p);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::Game;
    use crate::stocks::SHARES;
    use crate::world::{World, install_dir};

    /// A game that has begun, with rivals.
    fn started(rivals: usize) -> Game {
        let mut g = Game::new(World::load_us_east(&install_dir()).unwrap());
        g.add_ai(rivals);
        g.start_cities(None);
        g
    }

    #[test]
    #[ignore = "needs the original game"]
    fn places_change_their_size_at_once_and_stores_are_filled() {
        let mut g = started(1);
        let c = (0..g.world.cities.len()).find(|&c| g.producers[c].level == 1).unwrap();
        assert!(g.resize(c, true) && g.producers[c].level == 2 && g.world.cities[c].level == 2);
        assert!(g.resize(c, false) && g.resize(c, false) && !g.resize(c, false), "a village is the least");
        assert_eq!(g.producers[c].level, 0);
        while g.resize(c, true) {}
        assert_eq!(g.producers[c].level, 3, "a metropolis is the most");
        let i = g.world.cities.len();
        while g.resize(i, true) {}
        assert_eq!(g.producers[i].level, 2);
        while g.resize(i, false) {}
        assert_eq!(g.producers[i].level, 0);
        g.fill_store(i);
        assert!(g.producers[i].recipes.iter().all(|r| r.output.is_none() || r.stock_out >= r.max));
    }

    /// The messages of the time let go by are kept nowhere: not in the column at the top left, which
    /// each tick puts them in, nor among those that are known already.
    #[test]
    #[ignore = "needs the original game"]
    fn messages_of_the_time_let_go_by_are_gone_from_the_column_too() {
        let mut g = started(1);
        g.world.events.iter_mut().for_each(|e| (e.earliest, e.latest) = ((1, 1800), (12, 2100)));
        g.note("A message from before");
        let before = g.news.len();
        for _ in 0..3 {
            g.events.event_in = 1;
            assert!(g.skip(4) && g.events.event_in > 1, "a newspaper has come");
        }
        assert_eq!(g.news.len(), before);
        assert!(g.column.iter().all(|a| a.message < before), "{:?} of {before}", g.column);
        assert!(g.links.iter().all(|l| l.0 < before) && g.news_at.iter().all(|n| n.0 < before));
        // the next one is new again
        g.news.push("A message from after".into());
        g.tend_column();
        assert!(g.in_column(before));
    }

    #[test]
    #[ignore = "needs the original game"]
    fn rivals_come_and_go_in_a_running_game() {
        let mut g = started(2);
        assert!(g.skip(400));
        let had = g.players.len();
        let p = g.new_rival().expect("there is room for one more");
        assert_eq!((p, g.players.len(), g.companies.len()), (had, had + 1, had + 1));
        assert!(g.net.stations.iter().any(|s| s.owner == p), "it has its depot");
        assert!((0..had).all(|o| g.players[o].name != g.players[p].name), "somebody new");
        assert!(g.skip(1500) && g.trains.iter().any(|t| t.owner == p), "it plays");
        // it holds a patent and shares, and others hold shares in it
        g.events.held.push(crate::events::Held { patent: 0, owner: p, left: 100 });
        g.companies.iter_mut().for_each(|c| (c.free, c.held) = (SHARES, Default::default()));
        (g.companies[0].free, g.companies[0].held[p]) = (SHARES - 2, 2);
        (g.companies[p].free, g.companies[p].held[0]) = (SHARES - 3, 3);
        let (cash, price, prestige) = (g.players[0].cash, g.companies[p].sell_price(), g.players[0].prestige);
        g.close_rival(p);
        assert!(g.players[p].out && g.events.held.iter().all(|h| h.owner != p));
        assert!(g.companies.iter().all(|c| c.free == SHARES && c.held == <[u32; crate::players::MAX_PLAYERS]>::default()));
        assert_eq!((g.players[0].cash, g.players[0].prestige), (cash + 3 * price, prestige), "the player is paid and has won nothing");
        assert!(
            g.trains.iter().all(|t| t.owner != p)
                && g.net.stations.iter().all(|s| s.owner != p)
                && g.net.pieces.iter().all(|x| x.owner != p)
        );
        assert!(g.producers.iter().all(|x| x.holder != Some(p)));
        assert!(g.skip(400));
        while g.new_rival().is_some() {}
        assert_eq!(g.players.len(), crate::players::MAX_PLAYERS, "no more than there can be");
        (1..g.players.len()).for_each(|p| g.close_rival(p));
        assert!(!g.goals.over && g.skip(400), "the player goes on alone");
    }
}
