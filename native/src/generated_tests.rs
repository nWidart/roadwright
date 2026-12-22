//! A regular numbered map must play by the web game's rules on a phone, and
//! no other town may.
use super::*;

/// The web session loads the bytes, then turns the rules on.
fn web(bytes: &[u8]) -> Sim {
    let mut sim = Sim::from_bytes(bytes).unwrap();
    sim.set_generated_play(true);
    sim
}

/// Draw the street the guide suggests, with homes, a shop and a farm.
pub(crate) fn settle(game: &Game) {
    let street = game.suggest_street().unwrap();
    let (x, y) = (street.from_x + 175., street.from_y);
    let mut state = game.0.lock().unwrap();
    let sim = &mut state.sim;
    for (a, b, c, d) in [(x - 175., y, x + 175., y), (x, y, x, y + 100.)] {
        sim.road_click(a, b, 4., false, true, 30. / 3.6);
        assert!(sim.road_click(c, d, 4., false, true, 30. / 3.6));
        sim.road_stop();
    }
    assert!(sim.build_place(x + 110., y - 20., 9));
    let mut homes = 0;
    let mut shops = 0;
    for step in 0..12 {
        let px = x - 160. + step as f32 * 28.;
        for py in [y + 18., y - 18.] {
            if homes < 3 && sim.build_place(px, py, 0) {
                homes += 1;
            } else if shops < 1 && sim.build_place(px, py, 3) {
                shops += 1;
            }
        }
    }
    sim.build_end();
    assert!(homes > 0 && shops > 0);
}

#[test]
fn a_numbered_town_stays_equal_to_the_web_across_save_and_reopen() {
    let game = Game::generated(0);
    let mut fresh = Sim::generated(0);
    fresh.set_generated_play(true);
    assert!(game.generated_play());
    assert_eq!(game.save(), fresh.save());

    settle(&game);
    let mut browser = web(&game.save());
    for _ in 0..3 {
        // More than a day and a half, so a midnight falls in between.
        game.advance(4100);
        for _ in 0..4100 {
            browser.step();
        }
        let bytes = game.save();
        assert_eq!(bytes, browser.save());
        assert_eq!(
            game.0.lock().unwrap().sim.mission_card(),
            browser.mission_card()
        );
        assert_eq!(
            game.0.lock().unwrap().sim.city_finances(),
            browser.city_finances()
        );
        // Both sides reopen the file, one through each phone entry.
        let (people, designs) = (game.advance(0).people, game.designs());
        let opened = open_town(bytes.clone(), people, designs, vec![], true).unwrap();
        let restored = restore_town(bytes.clone(), true).unwrap();
        browser = web(&bytes);
        assert!(opened.generated_play() && restored.generated_play());
        for _ in 0..500 {
            browser.step();
        }
        opened.advance(500);
        restored.advance(500);
        assert_eq!(opened.save(), browser.save());
        assert_eq!(restored.save(), browser.save());
        game.advance(500);
        assert_eq!(
            game.save(),
            browser.save(),
            "a reopened town must not drift"
        );
    }
}

#[test]
fn the_rules_are_off_until_a_phone_asks_for_them() {
    let game = Game::generated(0);
    let bytes = game.save();
    let people = game.advance(0).people;
    assert!(!restore(bytes.clone()).unwrap().generated_play());
    assert!(
        !open_town(bytes, people, vec![], vec![], false)
            .unwrap()
            .generated_play()
    );
    assert!(!Game::new(0).generated_play());
}

#[test]
fn scenarios_the_hamlet_and_all_tools_never_use_the_rules() {
    assert!(!classic_town(None).unwrap().generated_play());
    for name in ["river", "peak", "freight"] {
        let game = classic_town(Some(name.into())).unwrap();
        assert!(!game.generated_play());
        // The save itself knows its scenario, whatever the phone says.
        let game = restore_town(game.save(), true).unwrap();
        assert!(!game.generated_play(), "{name}");
    }
    let game = Game::generated(0);
    game.unlock_tools();
    assert!(!game.generated_play());
    assert!(!restore_town(game.save(), true).unwrap().generated_play());
}
