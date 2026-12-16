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
