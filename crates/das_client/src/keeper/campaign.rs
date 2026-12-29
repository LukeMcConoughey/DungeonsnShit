//! What lasts from one dungeon to the next: which lands have fallen, what was
//! learned from it, and the dungeon that was left half finished.

use super::{Happening, Reign};
use crate::{options::Options, session::Leave, settings::data_dir};
use bevy::{app::AppExit, prelude::*};
use das_keep::{Event, Follower, Keep, KeepDef, Kind, Outcome, Side, world::Sentence};
use das_rules::Pcg32;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Arc};

/// Seconds between saves when nothing else calls for one.
const EVERY: f32 = 45.0;
/// Lords who may follow the Keeper around.
const RETINUE: usize = 2;
/// Minions who may.
const FRIENDS: usize = 3;

/// Enough to say on the title what is waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waiting {
    pub land: usize,
    pub wave: usize,
    pub time: f32,
}

#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Campaign {
    /// Lands whose Lords have been seen to, by their place in the list.
    pub won: Vec<usize>,
    pub boons: Vec<usize>,
    /// Lands whose Lords changed sides, the latest first.
    pub lords: Vec<usize>,
    /// Lords who were sold back, and Lords who were bled.
    pub sold: Vec<usize>,
    pub bled: Vec<usize>,
    /// The land whose Lord is on the rack, waiting to hear.
    pub judging: Option<usize>,
    /// Minions who come along, for as long as they live.
    pub friends: Vec<Follower>,
    /// Who is asking to.
    pub hopefuls: Vec<Follower>,
    /// Friends who did not make it, for the epilogue.
    pub lost: Vec<String>,
    /// Heroes buried, over all the lands.
    pub buried: u32,
    /// Boons still to choose one of.
    pub offer: Vec<usize>,
    /// Attacks survived where they never end.
    pub longest: usize,
    /// The land that is being looked at.
    #[serde(skip)]
    pub chosen: usize,
    /// Dungeons that were left, the latest first. One for each land.
    #[serde(skip)]
    pub waiting: Vec<Waiting>,
}

impl Campaign {
    pub fn load() -> Self {
        let dir = data_dir();
        let mut c: Self = fs::read_to_string(dir.join("campaign.ron"))
            .ok()
            .and_then(|t| ron::from_str(&t).map_err(|e| warn!("unreadable campaign: {e}")).ok())
            .unwrap_or_default();
        let mut left: Vec<_> = (0..12)
            .filter_map(|land| {
                let path = dir.join(file(land));
                let when = fs::metadata(&path).and_then(|m| m.modified()).ok()?;
                let w = heading(&fs::read_to_string(path).ok()?).filter(|w| w.land == land)?;
                Some((when, w))
            })
            .collect();
        left.sort_by_key(|l| std::cmp::Reverse(l.0));
        c.waiting = left.into_iter().map(|l| l.1).collect();
        c.chosen = c.won.iter().map(|w| w + 1).max().unwrap_or(0).min(4);
        c
    }

    /// Whether a land can be marched on yet.
    pub fn open(&self, def: &KeepDef, land: usize) -> bool {
        // Somewhere without an end only asks that one has seen one.
        land == 0 || self.won.contains(&(land - 1)) || def.lands[land].endless && !self.won.is_empty()
    }

    fn save(&self) {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default());
        match text {
            Ok(t) => write(&data_dir(), "campaign.ron", &t),
            Err(e) => warn!("could not save the campaign: {e}"),
        }
    }

    /// The dungeon that was left in a land.
    pub fn left(&self, land: usize) -> Option<Waiting> {
        self.waiting.iter().find(|w| w.land == land).copied()
    }

    /// Everybody who goes to a land. No Lord goes where he would meet himself.
    pub fn retinue(&self, def: &KeepDef, to: usize) -> Vec<Follower> {
        let lords = self.lords.iter().filter(|l| **l < def.lands.len() && **l != to).take(RETINUE);
        lords
            .map(|l| Follower::turned(&def.lands[*l].lord.name, *l))
            .chain(self.friends.iter().cloned())
            .collect()
    }

    /// Lets one of those who asked come along.
    pub fn bring(&mut self, i: usize) {
        if i < self.hopefuls.len() {
            let f = self.hopefuls.swap_remove(i);
            if self.friends.len() >= FRIENDS {
                // Whoever has done least stays behind.
                self.friends.sort_by_key(|f| std::cmp::Reverse(f.kills));
                self.friends.truncate(FRIENDS - 1);
            }
            self.friends.push(f);
        }
        self.hopefuls.clear();
        self.save();
    }

    /// Which Lord stays at home if another one is turned.
    pub fn displaced(&self) -> Option<usize> {
        self.lords.get(RETINUE - 1).copied()
    }

    /// Decides about the Lord on the rack.
    pub fn judge(&mut self, what: Sentence) {
        let Some(land) = self.judging.take() else { return };
        match what {
            Sentence::Turn => self.lords.insert(0, land),
            Sentence::Ransom => self.sold.push(land),
            Sentence::Bleed => self.bled.push(land),
        }
        self.save();
    }

    /// Takes one of the boons that are on offer.
    pub fn take(&mut self, boon: usize) {
        if self.offer.contains(&boon) {
            self.offer.clear();
            self.boons.push(boon);
            self.save();
        }
    }

    /// Counts who is left of those who came along, however it ended.
    fn reckon(&mut self, k: &Keep) {
        self.buried += k.kills;
        // Lords in your service can die in it.
        for f in &k.charter.retinue {
            let Some(l) = f.lord else { continue };
            if !k.units.iter().any(|u| u.lord == Some(l) && u.side == Side::Keeper && u.alive()) {
                self.lords.retain(|o| *o != l);
                self.lost.push(f.name.clone());
            }
        }
        // Only the living go on, and they are not who they were.
        let came = k.charter.retinue.iter().filter(|f| f.lord.is_none());
        for f in came {
            // They may have earned a longer name since.
            let still = k.units.iter().find(|u| {
                u.side == Side::Keeper && u.kind == f.kind && u.name.starts_with(f.name.as_str()) && u.alive()
            });
            let Some(i) = self.friends.iter().position(|o| o.name == f.name) else { continue };
            match still {
                Some(u) => {
                    let o = &mut self.friends[i];
                    (o.name, o.kills, o.level) = (u.name.to_string(), u.kills, u.level.clamp(o.level, 7));
                }
                None => self.lost.push(self.friends.remove(i).name),
            }
        }
    }

    /// Writes a victory down. The first over each Lord is worth a boon.
    fn win(&mut self, k: &Keep) {
        let land = k.charter.land;
        let settled = [&self.lords, &self.sold, &self.bled].iter().any(|l| l.contains(&land));
        self.judging = (k.racked && !settled && !k.land().endless).then_some(land);
        self.hopefuls = k
            .veterans(8)
            .into_iter()
            .filter(|f| f.kind != Kind::Skeleton && !self.friends.iter().any(|o| o.name == f.name))
            .take(3)
            .collect();
        if !self.won.contains(&land) {
            self.won.push(land);
            let mut left: Vec<usize> = (0..k.def.boons.len()).filter(|b| !self.boons.contains(b)).collect();
            let mut dice = Pcg32::new(k.charter.seed, 41);
            self.offer = (0..3.min(left.len()))
                .map(|_| left.swap_remove(dice.below(left.len() as u32) as usize))
                .collect();
            self.chosen = (land + 1).min(k.def.lands.len() - 1);
        }
    }
}

/// Written aside first, so a crash cannot leave half a file.
fn write(dir: &Path, name: &str, text: &str) {
    let aside = dir.join(format!("{name}.new"));
    let done = fs::create_dir_all(dir)
        .and_then(|()| fs::write(&aside, text))
        .and_then(|()| fs::rename(&aside, dir.join(name)));
    if let Err(e) = done {
        warn!("could not write {name}: {e}");
    }
}

/// The first line of a saved dungeon: land, attacks so far, and seconds.
fn heading(text: &str) -> Option<Waiting> {
    let mut words = text.lines().next()?.strip_prefix("// ")?.split(' ');
    Some(Waiting {
        land: words.next()?.parse().ok()?,
        wave: words.next()?.parse().ok()?,
        time: words.next()?.parse().ok()?,
    })
}

fn file(land: usize) -> String {
    format!("dungeon-{land}.ron")
}

fn describe(k: &Keep) -> Waiting {
    Waiting { land: k.charter.land, wave: k.wave, time: k.time }
}

/// Reads the dungeon that was left.
pub fn resume(def: Arc<KeepDef>, land: usize) -> Result<Keep, String> {
    let text = fs::read_to_string(data_dir().join(file(land))).map_err(|e| e.to_string())?;
    Keep::restore(def, &text).map_err(|e| e.to_string())
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Campaign::load())
        .add_systems(PreUpdate, keep_safe.after(super::reign).run_if(resource_exists::<Reign>))
        .add_systems(Last, last_words.run_if(resource_exists::<Reign>));
}

fn put_away(k: &Keep, campaign: &mut Campaign) {
    let w = describe(k);
    match k.save() {
        Ok(text) => {
            campaign.waiting.retain(|o| o.land != w.land);
            campaign.waiting.insert(0, w);
            // The disk may take its time. The dungeon does not wait for it.
            std::thread::spawn(move || {
                write(&data_dir(), &file(w.land), &format!("// {} {} {}\n{text}", w.land, w.wave, w.time));
            });
        }
        Err(e) => warn!("{e}"),
    }
}

/// Saves after every attack, every so often, and on the way out.
fn keep_safe(
    mut events: MessageReader<Happening>,
    mut leaves: MessageReader<Leave>,
    reign: Res<Reign>,
    options: Res<Options>,
    mut campaign: ResMut<Campaign>,
    mut last: Local<(f32, usize)>,
) {
    let k = &reign.keep;
    let leaving = leaves.read().count() > 0;
    // A bot has nothing worth keeping.
    if options.autoplay || options.shots.is_some() {
        events.clear();
        return;
    }
    if k.time < last.0 {
        *last = (k.time, k.wave);
    }
    for Happening(e) in events.read() {
        let Event::Ended(o) = e else { continue };
        campaign.reckon(k);
        if *o == Outcome::Won {
            campaign.win(k);
        }
        if k.land().endless {
            campaign.longest = campaign.longest.max(k.wave);
        }
        campaign.save();
        campaign.waiting.retain(|w| w.land != k.charter.land);
        if let Err(e) = fs::remove_file(data_dir().join(file(k.charter.land))) {
            debug!("no dungeon to forget: {e}");
        }
    }
    if k.outcome == Outcome::Going && (leaving || k.wave != last.1 || k.time - last.0 > EVERY) {
        *last = (k.time, k.wave);
        put_away(k, &mut campaign);
    }
}

fn last_words(mut exits: MessageReader<AppExit>, reign: Res<Reign>, options: Res<Options>) {
    let k = &reign.keep;
    if exits.read().count() == 0 || options.autoplay || options.shots.is_some() || k.outcome != Outcome::Going
    {
        return;
    }
    let w = describe(k);
    if let Ok(text) = k.save() {
        write(&data_dir(), &file(w.land), &format!("// {} {} {}\n{text}", w.land, w.wave, w.time));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_keep::Charter;

    #[test]
    fn a_saved_dungeon_says_what_it_is() {
        let def = Arc::new(KeepDef::embedded().expect("valid content"));
        let k = Keep::found(def.clone(), Charter { land: 2, seed: 4, ..Charter::default() });
        let text = format!("// 2 1 63.5\n{}", k.save().expect("writes"));
        assert_eq!(heading(&text), Some(Waiting { land: 2, wave: 1, time: 63.5 }));
        assert_eq!(Keep::restore(def, &text).expect("reads").charter.land, 2);
    }

    #[test]
    fn lands_open_one_after_another() {
        let def = KeepDef::embedded().expect("valid content");
        let mut c = Campaign::default();
        assert!(c.open(&def, 0) && !c.open(&def, 1) && !c.open(&def, 5));
        c.won.push(0);
        assert!(c.open(&def, 1) && !c.open(&def, 2) && c.open(&def, 5));
    }

    #[test]
    fn a_first_victory_offers_three_different_boons() {
        let def = Arc::new(KeepDef::embedded().expect("valid content"));
        let k = Keep::found(def, Charter { seed: 9, ..Charter::default() });
        let mut c = Campaign::default();
        c.win(&k);
        let mut o = c.offer.clone();
        o.sort_unstable();
        o.dedup();
        assert_eq!((o.len(), c.won.as_slice()), (3, &[0][..]));
        // Only the first time.
        c.offer.clear();
        c.win(&k);
        assert!(c.offer.is_empty());
    }
}
