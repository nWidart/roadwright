use super::*;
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
    assert!(game.unlock_tile(-1, 1, bad.revision));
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
