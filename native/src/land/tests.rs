use super::*;
use crate::transit::BusProposal;
use crate::{classic_town, restore_town};
use std::sync::Arc;

/// Map 2 has its copper beyond the first tiles. At level 4 the deck holds the
/// mine, and one bad purchase puts it out of reach.
fn level_four(buy: &[Tile]) -> Arc<Game> {
    let (graph, mut town) = sim::maps::made_up(2);
    town.set_generated_play(true);
    let mut world = sim::world::World::new(graph);
    world.budget_mut().set_free(false);
    for _ in 1..4 {
        town.advance_level(&mut world);
    }
    for &(x, y) in buy {
        assert!(world.terrain_mut().tiles.unlock(x, y));
    }
    restore_town(sim::save::save(&world, &town), true).unwrap()
}

fn unlocked(game: &Game) -> Vec<i32> {
    game.map().unlocked
}

#[test]
fn a_scout_warns_before_the_last_token_then_relief_opens_the_site() {
    let game = level_four(&[(-1, 0), (0, 1)]);
    assert!(game.land_offer().is_none());
    let bad = game.scout_tile(-1, 1).unwrap();
    assert_eq!(bad.title, "Tile (-1, 1)");
    assert_eq!((bad.tokens, bad.owed), (1, 0));
    assert_eq!(bad.balance, "1 token available");
    assert_eq!(bad.unlock, "Unlock anyway · 1 token");
    let warning = bad.warning.as_ref().unwrap();
    assert_eq!(warning.title, "Keep a route to the copper mine");
    assert_eq!(
        warning.button,
        format!("Show tile ({}, {})", warning.x, warning.y)
    );
    let good = game.scout_tile(warning.x, warning.y).unwrap();
    assert!(good.warning.is_none());
    assert_eq!(good.unlock, "Unlock tile · 1 token");
    assert_eq!(good.sites_note, "Select to locate");
    let mine = good
        .sites
        .iter()
        .find(|site| site.model == "Copper mine")
        .unwrap();
    assert_eq!(mine.hint, "Unlock this tile before building.");
    assert_eq!(mine.street.len(), 4);
    assert_eq!(mine.note, "needs a street");
    assert_eq!(mine.label, "Copper mine · Proposed street in white");

    // The player buys the bad tile anyway.
    assert_eq!(game.buy_tile(-1, 1, bad.revision, bad.level), "");
    let Some(LandOffer::Relief { scout }) = game.land_offer() else {
        panic!("no relief");
    };
    assert_eq!((scout.x, scout.y), (warning.x, warning.y));
    let relief = scout.relief.as_ref().unwrap();
    assert_eq!(relief.title, "Copper mine needs a site");
    assert_eq!(relief.button, "Take land advance");
    assert_eq!(
        relief.text,
        format!(
            "Open ({}, {}). Repay 1 token from future levels.",
            scout.x, scout.y
        )
    );
    assert!(scout.warning.is_none() && scout.unlock.is_empty());
    assert_eq!(scout.balance, "0 tokens available");
    assert_eq!(game.map().land_debt, "");
    assert_eq!(
        game.advance_land(scout.x, scout.y, bad.revision, bad.level),
        "The town changed. Scout the tile again."
    );
    assert_eq!(
        game.advance_land(-2, 0, scout.revision, scout.level),
        "Tile unavailable. Scout the map again."
    );
    assert_eq!(
        game.advance_land(scout.x, scout.y, scout.revision, scout.level),
        ""
    );
    // The same town reopened still points at the borrowed site.
    let Some(LandOffer::Site { site }) = game.land_offer() else {
        panic!("no site");
    };
    assert_eq!(site, relief.site);
    let copy = restore_town(game.save(), true).unwrap();
    assert_eq!(copy.land_offer(), Some(LandOffer::Site { site }));
    let next = game.scout_tile(-2, 0).unwrap();
    assert_eq!(next.balance, "0 tokens available · 1 token owed");
    assert_eq!(
        game.map().land_debt,
        "The next city level repays the token your town owes."
    );
    // The next level repays the advance before it gives a token.
    let next = game.progression().mission.unwrap().next;
    assert_eq!(next.level, 5);
    let award = sim::progress::level_spec(5).tile_tokens;
    assert_eq!(next.tile_tokens, award.saturating_sub(1));
}

#[test]
fn an_exchange_can_be_undone_and_done_again() {
    let game = level_four(&[(-1, 0), (0, 1), (-1, 1)]);
    let before = unlocked(&game);
    let target = game.map().unlockable;
    let scout = target
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|&[x, y]| game.scout_tile(x, y))
        .find(|scout| !scout.swaps.is_empty())
        .expect("a tile to swap");
    assert!(scout.unlock.is_empty(), "no token is needed");
    let swap = &scout.swaps[0];
    assert_eq!(
        swap.label,
        format!(
            "Swap ({}, {}) for ({}, {})",
            swap.x, swap.y, scout.x, scout.y
        )
    );
    let exchange =
        |revision, level| game.exchange_tile(swap.x, swap.y, scout.x, scout.y, revision, level);
    assert_ne!(exchange(scout.revision + 1, scout.level), "");
    assert_ne!(exchange(scout.revision, scout.level + 1), "");
    assert_eq!(unlocked(&game), before);
    assert_eq!(exchange(scout.revision, scout.level), "");
    let after = unlocked(&game);
    let has = |tiles: &[i32], x, y| tiles.as_chunks::<2>().0.contains(&[x, y]);
    assert!(has(&after, scout.x, scout.y) && !has(&after, swap.x, swap.y));
    assert_eq!(game.map().tiles[5], 0.);
    assert!(game.advance(0).can_undo);
    assert!(game.undo());
    let mut undone = unlocked(&game);
    undone.sort_unstable();
    let mut sorted = before.clone();
    sorted.sort_unstable();
    assert_eq!(undone, sorted);
    assert!(game.redo());
    assert_eq!(unlocked(&game), after);
    assert_ne!(exchange(scout.revision, scout.level), "", "a stale card");
}

#[test]
fn an_older_map_can_allow_one_dry_site() {
    let route: Route = serde_json::from_value(serde_json::json!({
        "model": "Iron mine", "next": [1, 2], "path": [], "permit": true,
        "site": {"model": "Iron mine", "point": [3.0, 4.0], "street": null},
    }))
    .unwrap();
    let card = relief(route, 2);
    assert_eq!(card.button, "Allow this site");
    assert!(card.text.starts_with("No regular mine site found"));
    assert_eq!(card.site.hint, "Site beside an existing street.");
    assert_eq!(card.site.label, "Iron mine · Existing street");
    assert_eq!(card.site.note, "existing street");

    let route: Route = serde_json::from_value(serde_json::json!({
        "model": "Farm", "next": [1, 2], "path": [[1, 2], [1, 3], [1, 4]], "permit": false,
        "site": {"model": "Farm", "point": [3.0, 4.0], "street": null},
    }))
    .unwrap();
    assert_eq!(
        relief(route, 1).text,
        "Open (1, 2) and (1, 3) and (1, 4). Spend 1 token now. Repay 2 tokens from future levels."
    );
}

#[test]
fn a_town_without_the_rules_has_nothing_to_scout() {
    let game = classic_town(None).unwrap();
    let tile = game.map().unlockable;
    assert!(game.scout_tile(tile[0], tile[1]).is_none());
    assert!(game.land_offer().is_none());
    let revision = game.map().revision;
    assert_ne!(game.advance_land(tile[0], tile[1], revision, 1), "");
    assert_ne!(game.exchange_tile(0, 0, tile[0], tile[1], revision, 1), "");
}

#[test]
fn a_level_up_makes_a_scouting_card_stale() {
    let game = classic_town(Some("river".into())).unwrap();
    let street = crate::StreetShape::Straight;
    let bridge = game.preview_street(130., 400., 370., 400., 6., street);
    assert!(game.build_street(bridge.unwrap().id));
    let before = game.map();
    assert_eq!(game.progression().level, 1);
    assert_eq!(game.advance(4000).level, 2);
    let now = game.map();
    assert_eq!(now.revision, before.revision, "a level up is not an edit");
    let (x, y) = (now.unlockable[0], now.unlockable[1]);
    assert_eq!(
        game.buy_tile(x, y, before.revision, 1),
        "The town changed. Scout the tile again."
    );
    assert_eq!(unlocked(&game), now.unlocked);
    assert_eq!(game.buy_tile(x, y, now.revision, 2), "");
    assert_ne!(unlocked(&game), now.unlocked);
    let after = game.map().revision;
    assert_eq!(
        game.buy_tile(x, y, after, 2),
        "Tile unavailable. Scout the map again."
    );
}

/// Swap for a tile, then buy one that only this tile joins to the town. Undo
/// can no longer take the swap back.
fn buy_beyond_a_swap(game: &Game) {
    let next_to = |a: [i32; 2], b: [i32; 2]| a[0].abs_diff(b[0]) + a[1].abs_diff(b[1]) == 1;
    let target = game.map().unlockable;
    let mut outer = None;
    for &[x, y] in target.as_chunks::<2>().0 {
        let Some(scout) = game.scout_tile(x, y) else {
            continue;
        };
        for swap in scout.swaps {
            let said = game.exchange_tile(swap.x, swap.y, x, y, game.map().revision, 4);
            assert_eq!(said, "");
            let map = game.map();
            let land = map.unlocked.as_chunks::<2>().0;
            outer = (map.unlockable.as_chunks::<2>().0.iter().copied()).find(|&tile| {
                let joined = land.iter().filter(|&&own| next_to(own, tile));
                joined.eq([&[x, y]]) && !next_to(tile, [swap.x, swap.y])
            });
            if outer.is_some() {
                break;
            }
            assert!(game.undo());
        }
        if outer.is_some() {
            break;
        }
    }
    let [x, y] = outer.expect("a tile beyond the swapped one");
    assert_eq!(game.refusal(), "");
    assert_eq!(game.buy_tile(x, y, game.map().revision, 4), "");
}

const STUCK: &str = "The tile is in use or would cut off another tile.";

#[test]
fn a_refused_undo_of_an_exchange_says_why() {
    let game = level_four(&[(-1, 0), (0, 1)]);
    buy_beyond_a_swap(&game);
    assert!(!game.undo());
    assert_eq!(game.refusal(), STUCK);
    // A preview keeps its own note, and a redo with nothing to do has none.
    game.building_site(0., 0., 0, None, true);
    assert_eq!(game.refusal(), STUCK);
    assert!(!game.redo());
    assert_eq!(game.refusal(), "");
}

/// Draw a street on the first dry spot of the town, then start a row of homes
/// beside it and leave the row open. Returns `homes` from before the
/// row.
fn open_row(game: &Game) -> usize {
    let before = homes(game);
    for i in 0..400 {
        let shape = crate::StreetShape::Straight;
        let (x, y) = ((i % 20) as f32 * 40., (i / 20) as f32 * 40.);
        let plan = game.preview_street(x, y, x + 120., y, 2., shape);
        if !plan.is_some_and(|plan| plan.allowed && game.build_street(plan.id)) {
            continue;
        }
        for (step, side) in (1..5).flat_map(|step| [(step, 18.), (step, -18.)]) {
            let row = game.place_in_row(x + step as f32 * 24., y + side, 0);
            if row.unwrap().built {
                return before;
            }
        }
    }
    panic!("no room for a home");
}

fn row_open(game: &Game) -> bool {
    game.0.lock().unwrap().row.is_some()
}

/// Grows with each building.
fn homes(game: &Game) -> usize {
    game.0.lock().unwrap().sim.buildings().len()
}

fn first_swap(game: &Game) -> (LandScout, [i32; 2]) {
    let target = game.map().unlockable;
    let found = target.as_chunks::<2>().0.iter().find_map(|&[x, y]| {
        let scout = game.scout_tile(x, y)?;
        let swap = scout.swaps.first()?;
        let own = [swap.x, swap.y];
        Some((scout, own))
    });
    found.expect("a tile to swap")
}

#[test]
fn a_land_purchase_ends_an_open_row_first() {
    let game = level_four(&[(-1, 0), (0, 1), (-1, 1)]);
    let before = open_row(&game);
    let built = homes(&game);
    assert!(built > before);
    // The card was read while the row was open. It is still good.
    let (scout, [x, y]) = first_swap(&game);
    assert!(row_open(&game));
    let land = unlocked(&game);
    let said = game.exchange_tile(x, y, scout.x, scout.y, scout.revision, scout.level);
    assert_eq!(said, "");
    assert!(!row_open(&game));
    assert_ne!(unlocked(&game), land);
    // Undo takes back the last edit, the exchange, then the row.
    assert!(game.undo());
    assert_eq!(unlocked(&game).len(), land.len());
    assert!(
        !unlocked(&game)
            .as_chunks::<2>()
            .0
            .contains(&[scout.x, scout.y])
    );
    assert_eq!(homes(&game), built);
    assert!(game.undo());
    assert_eq!(homes(&game), before);

    // Undo does not sell a tile. It takes back the row before the purchase.
    let game = level_four(&[(-1, 0), (0, 1)]);
    let before = open_row(&game);
    let map = game.map();
    let (x, y) = (map.unlockable[0], map.unlockable[1]);
    assert_eq!(game.buy_tile(x, y, map.revision, 4), "");
    assert!(!row_open(&game));
    assert!(game.undo());
    assert_eq!(homes(&game), before);
    assert_eq!(unlocked(&game).len(), map.unlocked.len() + 2);
}

#[test]
fn a_stale_card_leaves_an_open_row_alone() {
    let game = level_four(&[(-1, 0), (0, 1)]);
    open_row(&game);
    let map = game.map();
    let (x, y) = (map.unlockable[0], map.unlockable[1]);
    assert_ne!(game.buy_tile(x, y, map.revision + 1, 4), "");
    assert!(row_open(&game));
}

#[test]
fn reading_the_town_leaves_an_open_row_alone() {
    let game = level_four(&[(-1, 0), (0, 1)]);
    let before = open_row(&game);
    let map = game.map();
    game.suggest_street();
    game.scout_tile(map.unlockable[0], map.unlockable[1])
        .unwrap();
    game.land_offer();
    game.default_bus_fleet();
    let draft = BusProposal {
        id: 0,
        stops: vec![0., 0., 100., 0.],
        periods: vec![0, 2],
        interval: 0,
    };
    game.bus_draft_notes(draft).unwrap();
    game.progression();
    game.road_report();
    game.finance_notes();
    game.next_unlocks();
    game.bus_lines();
    game.bus_stop_notes();
    game.refusal();
    assert!(row_open(&game));
    assert!(game.undo());
    assert_eq!(homes(&game), before);
}

#[test]
fn undo_takes_back_an_open_row_before_it_refuses() {
    let game = level_four(&[(-1, 0), (0, 1)]);
    buy_beyond_a_swap(&game);
    let before = open_row(&game);
    assert!(game.undo());
    assert_eq!((homes(&game), game.refusal()), (before, String::new()));
    assert!(game.undo(), "the street of the row");
    assert!(!game.undo());
    assert_eq!(game.refusal(), STUCK);
    // An open row has nothing to do again, so redo has no reason to give.
    open_row(&game);
    assert!(!game.redo());
    assert_eq!(game.refusal(), "");
    assert!(game.undo());
    assert_eq!((homes(&game), game.refusal()), (before, String::new()));
}
