use crate::{InspectionRequest, StreetShape, classic_town};

#[test]
fn the_broken_crossing_shows_live_advice_without_a_reward_or_a_change_of_selection() {
    let game = classic_town(Some("river".into())).unwrap();
    let first = game.advance(0);
    assert!(first.mail.unwrap().open.is_empty());
    assert!(game.advance(1).mail.is_none());
    for _ in 0..8 {
        game.advance(1200);
        let mail = game.advance(0).mail.unwrap();
        let Some(letter) = mail.open.first() else {
            continue;
        };
        assert!(letter.help.contains("one-way"), "{}", letter.help);
        assert_eq!((letter.reward, letter.needed), (0, 0));
        let id = letter.writer.clone();
        let picked = game.inspect(InspectionRequest::Entity { id }).unwrap();
        assert_eq!(picked.writer.as_ref(), Some(&letter.writer));
        let before = game.save();
        assert_eq!(game.advance(0).mail.unwrap().open[0].said, letter.said);
        assert_eq!(
            game.inspect(InspectionRequest::Refresh).unwrap().note,
            picked.note
        );
        assert_eq!(game.save(), before);
        let bridge = game
            .preview_street(130., 400., 370., 400., 4., StreetShape::Straight)
            .unwrap();
        assert!(game.build_street(bridge.id));
        assert!(
            game.advance(0).mail.unwrap().open[0]
                .help
                .contains("Route open")
        );
        game.advance(1200);
        let mail = game.advance(0).mail.unwrap();
        assert!(mail.open.is_empty());
        assert_eq!(mail.thanks[0].paid, 0);
        return;
    }
    panic!("no letter about the missing crossing");
}

#[test]
fn the_progress_line_follows_the_rules_of_the_town() {
    use super::{progress, quote};
    assert_eq!(quote("Ada: the wait is long"), "“The wait is long”");
    assert_eq!(
        progress(1, false, false),
        "1 of 2 quick drives to work. 2 in a row answer the letter and pay $50."
            .replace("$50", &format!("${}", sim::budget::FOR_A_LETTER))
    );
    let reliable = progress(0, true, true);
    assert!(reliable.starts_with("0 of 2 reliable trips to work. Drive, walk or ride."));
    assert!(reliable.ends_with(" Missed service breaks the run. 2 in a row answer the letter."));
}

#[test]
fn letters_in_a_played_town_carry_their_words() {
    let game = crate::Game::generated(0);
    crate::generated_tests::settle(&game);
    let (mut read, mut routes) = (0, 0);
    for _ in 0..40 {
        game.advance(1200);
        for letter in game.advance(0).mail.unwrap().open {
            read += 1;
            assert!(letter.quote.starts_with('“') && letter.said.contains(": "));
            assert_eq!(letter.progress.is_empty(), !letter.help.is_empty());
            assert_eq!(letter.pin_note.is_empty(), !letter.help.is_empty());
            if letter.help.is_empty() {
                assert!(letter.progress.contains("reliable trips"));
            }
            if letter.help.contains("Observed freight from Farm") {
                routes += 1;
                let id = letter.writer.clone();
                let request = InspectionRequest::Entity { id: id.clone() };
                let picked = game.inspect(request).unwrap();
                let route = picked.noise_route;
                // From the middle of the farm to the middle of the shop.
                let rows = game.map().buildings;
                let model = |x: f32, y: f32| {
                    let rows = rows.as_chunks::<6>().0;
                    rows.iter().find(|row| row[..2] == [x, y]).unwrap()[3]
                };
                assert_eq!(model(route[0], route[1]), 9.);
                assert_eq!(model(route[route.len() - 2], route[route.len() - 1]), 3.);
                let copy = crate::restore_town(game.save(), true).unwrap();
                let again = copy.inspect(InspectionRequest::Entity { id }).unwrap();
                assert_eq!(again.noise_route, route, "it survives a reload");
            }
        }
    }
    assert!(read > 0 && routes > 0);
}
