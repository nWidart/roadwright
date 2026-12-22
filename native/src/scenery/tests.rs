use super::noise::noise;
use super::water::{LAKE, RIVER, Shape};
use super::*;
use crate::{classic_town, restore, theme};
use serde_json::Value;
use std::sync::Arc;

/// Numbers from the web's own code: see app/test/native-scenery.test.mjs.
fn web() -> Value {
    serde_json::from_str(include_str!("web.json")).unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    let all = value.as_array().unwrap().iter();
    all.map(|v| v.as_f64().unwrap()).collect()
}

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap()
}

#[track_caller]
fn assert_near(found: f64, wanted: f64, by: f64) {
    assert!((found - wanted).abs() <= by, "{found} is not {wanted}");
}

fn towns() -> [(&'static str, Arc<Game>); 3] {
    let playtest = |town: &str| restore(game_bytes(town)).unwrap();
    [
        ("hamlet", classic_town(None).unwrap()),
        (
            "level-10",
            playtest(include_str!(
                "../../../app/src/towns/playtests/level-10.json"
            )),
        ),
        (
            "level-25",
            playtest(include_str!(
                "../../../app/src/towns/playtests/level-25.json"
            )),
        ),
    ]
}

/// The base64 text of the `game` field of a town file, as bytes.
fn game_bytes(town: &str) -> Vec<u8> {
    let town: Value = serde_json::from_str(town).unwrap();
    let letters = town["game"].as_str().unwrap().trim_end_matches('=');
    let (mut bytes, mut bits, mut held) = (Vec::new(), 0u32, 0);
    for letter in letters.bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        bits = bits << 6 | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    bytes
}

fn outlines(coat: &Coat) -> Vec<Vec<[f32; 2]>> {
    lines(&coat.shapes, 0)
        .map(|line| line.points.to_vec())
        .collect()
}

/// Every x and y of a coat of lines or outlines.
fn total(coat: &Coat) -> f64 {
    let points = outlines(coat).concat();
    points.as_flattened().iter().copied().map(f64::from).sum()
}

#[test]
fn chance_and_wavering_edges_match_the_web() {
    let web = web();
    for pair in list(&web["noise"]) {
        assert_eq!(noise(pair[0].as_i64().unwrap()), pair[1].as_f64().unwrap());
    }
    for sample in list(&web["fields"]) {
        let [x, y, edge, alpha] = numbers(sample)[..] else {
            panic!()
        };
        let away = water::away([x, y], edge);
        assert_near(1. - smoothstep(-0.1, 0.55, away), alpha, 0.01);
    }
    assert_eq!(web["fieldColour"], water::field_colour());
    for shade in list(&web["water"]) {
        assert_eq!(shade[1], water::water_colour(shade[0].as_f64().unwrap()));
    }
    for sample in list(&web["verges"]) {
        let [x, y, grass, earth] = numbers(sample)[..] else {
            panic!()
        };
        assert_near(verge::grass_reach([x, y], 2.), grass, 0.001);
        assert_near(verge::earth_reach([x, y], 2.), earth, 0.01);
    }
}

#[test]
fn a_field_fades_in_coats_that_add_up() {
    for alpha in [0.125, 0.375, 0.5, 0.875] {
        let away = water::fades_to(alpha);
        assert_near(1. - smoothstep(-0.1, 0.55, away), alpha, 1e-9);
    }
    let country = towns()[0].1.country();
    let fields: Vec<_> = country
        .iter()
        .filter(|coat| coat.texture == Some(Texture::Field))
        .collect();
    let mut seen = 0.;
    for (i, coat) in fields.iter().enumerate() {
        seen += (1. - seen) * f64::from(coat.alpha);
        assert_near(seen, (i + 1) as f64 / fields.len() as f64, 1e-6);
    }
    // Each coat lies inside the one under it.
    let area = |coat: &Coat| -> f32 {
        let around = |line: &Vec<[f32; 2]>| -> f32 {
            let turn = |i: usize| {
                let (a, b) = (line[i], line[(i + 1) % line.len()]);
                a[0] * b[1] - b[0] * a[1]
            };
            (0..line.len()).map(turn).sum::<f32>().abs()
        };
        outlines(coat).iter().map(around).sum()
    };
    assert!(
        fields
            .windows(2)
            .all(|pair| area(pair[0]) > area(pair[1]) && area(pair[1]) > 0.)
    );
}

#[test]
fn the_country_matches_the_web() {
    let web = web();
    for (name, game) in towns() {
        let web = &web["towns"][name];
        let terrain = game.map().terrain;
        let shapes = water::shapes(&terrain);
        let band: Vec<_> = shapes
            .iter()
            .filter(|shape| shape.kind == 3)
            .flat_map(|shape| water::normals(&shape.points))
            .flat_map(|(at, out)| [at[0] + 7. * out[0], at[1] + 7. * out[1]])
            .collect();
        for (found, wanted) in band.iter().zip(numbers(&web["fieldPoints"])) {
            assert_near(*found, wanted, 0.001);
        }

        let country = game.country();
        let flat = [theme::SAND, theme::WATER_EDGE, theme::SHALLOWS].map(Some);
        let mut found: Vec<_> = country
            .iter()
            .filter(|coat| coat.kind != CoatKind::Triangles && flat.contains(&coat.colour))
            .collect();
        // The web fills a lake before it strokes its edge.
        found.sort_by_key(|coat| flat.iter().position(|colour| *colour == coat.colour));
        for wanted in list(&web["terrain"]) {
            let line = wanted[0] == "stroke";
            let same = found.iter().any(|coat| {
                let count = outlines(coat).len();
                let near = |a: f64, b: &Value| (a - b.as_f64().unwrap()).abs() < 0.5;
                (coat.kind == CoatKind::Line) == line
                    && Some(wanted[1].as_u64().unwrap() as u32) == coat.colour
                    && (f64::from(coat.width) - wanted[2].as_f64().unwrap()).abs() < 0.01
                    && count as u64 == wanted[3].as_u64().unwrap()
                    // An outline goes on to its second corner to close.
                    && (near(total(coat), &wanted[4]) || (line && !coat.round_ends))
            });
            assert!(same, "{name} lacks {wanted}");
        }

        let faces: Vec<_> = country
            .iter()
            .filter(|coat| coat.kind == CoatKind::Triangles)
            .flat_map(|coat| coat.shapes.as_chunks::<7>().0.to_vec())
            .collect();
        assert_eq!(faces.len() as u64, web["peaks"]["count"]);
        let points = faces.iter().flat_map(|face| &face[1..]);
        let points: f64 = points.copied().map(f64::from).sum();
        assert_near(points, web["peaks"]["points"].as_f64().unwrap(), 1.);
        for (face, colour) in faces.iter().zip(list(&web["peaks"]["colours"])) {
            assert_eq!(face[0] as u64, *colour);
        }
        let shadow = country.iter().find(|coat| coat.colour == Some(0));
        assert_eq!(f64::from(shadow.unwrap().alpha), f64::from(0.16_f32));
    }
    assert_eq!(web["shade"], 0.16);
}

#[test]
fn ripples_run_along_a_river() {
    let shapes = [Shape {
        kind: RIVER,
        width: 20.,
        points: vec![[0., 0.], [0., 50.]],
    }];
    let coats = water::water(&shapes);
    let last = coats.last().unwrap();
    assert_eq!((last.texture, last.colour), (Some(Texture::Water), None));
    assert_near(last.angle.into(), PI / 2., 1e-6);
    // Banks first, and each shade narrower than the one before.
    assert!(
        coats
            .windows(2)
            .all(|pair| pair[0].width >= pair[1].width || pair[1].texture.is_some())
    );
}

/// The colour that shows at a place once every coat is laid.
fn seen(coats: &[Coat], at: Point) -> Option<u32> {
    let covers = |coat: &&Coat| {
        outlines(coat).iter().any(|line| {
            let mut pairs = line.windows(2).map(|pair| (wide(pair[0]), wide(pair[1])));
            if coat.kind == CoatKind::Line {
                return pairs.any(|(a, b)| verge::distance(a, b, at) < f64::from(coat.width) / 2.);
            }
            let last = (wide(line[line.len() - 1]), wide(line[0]));
            let crossings = pairs.chain([last]).filter(|(a, b)| {
                (a[1] > at[1]) != (b[1] > at[1])
                    && at[0] < a[0] + (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1])
            });
            crossings.count() % 2 == 1
        })
    };
    let coloured = coats.iter().filter(|coat| coat.colour.is_some());
    coloured.rev().find(covers)?.colour
}

#[test]
fn a_lake_covers_the_end_of_the_river_that_runs_into_it() {
    let lake = || Shape {
        kind: LAKE,
        width: 0.,
        points: (0..32)
            .map(|i| f64::from(i) * PI / 16.)
            .map(|turn| [100. * turn.cos(), 100. * turn.sin()])
            .collect(),
    };
    let river = Shape {
        kind: RIVER,
        width: 24.,
        points: vec![[-300., 0.], [-20., 0.]],
    };
    let alone = water::water(&[lake()]);
    let mouth = water::water(&[lake(), river]);
    for x in (-94..0).step_by(3) {
        let at = [f64::from(x), 1.];
        assert_eq!(seen(&mouth, at), seen(&alone, at), "at {at:?}");
    }
    assert_ne!(seen(&mouth, [-150., 1.]), seen(&alone, [-150., 1.]));

    // A lake is wide, so its shades have to be close to look smooth.
    let shades = &alone[alone
        .iter()
        .position(|c| c.colour == Some(theme::SHALLOWS))
        .unwrap()..];
    for pair in shades.windows(2) {
        let [Some(a), Some(b)] = [pair[0].colour, pair[1].colour] else {
            continue;
        };
        let apart = |shift: u32| (a >> shift & 255).abs_diff(b >> shift & 255);
        assert!(
            [0, 8, 16].into_iter().all(|shift| apart(shift) <= 8),
            "{a:x} {b:x}"
        );
    }
}

#[test]
fn trees_make_room_as_on_the_web() {
    let web = web();
    for (name, game) in towns() {
        let web = &web["towns"][name]["trees"];
        let trees = game.standing_trees().trees;
        let trees = trees.as_chunks::<5>().0;
        assert_eq!(game.map().trees.len() as u64 / 3, web["all"]);
        assert_eq!(trees.len() as u64, web["standing"], "{name}");
        for kind in 0..3 {
            let mine: Vec<_> = trees.iter().filter(|tree| tree[3] == kind as f32).collect();
            assert_eq!(mine.len() as u64, web["kinds"][kind]);
            let [x, y, turn] = numbers(&web["crowns"][kind])[..] else {
                panic!()
            };
            assert_near(mine[0][0].into(), x, 0.011);
            assert_near(mine[0][1].into(), y, 0.011);
            // The first corner of a fir points up.
            let first = if kind == 2 {
                -PI / 2.
            } else {
                mine[0][4].into()
            };
            assert_near(first, turn, 0.05);
        }
        // x, y and radius of the two glints on each crown.
        let glints = trees.iter().map(|&[x, y, r, ..]| {
            let [x, y, r] = [x, y, r].map(f64::from);
            2. * (x + y) - r * (0.42 + 0.25 + 0.12 + 0.5) + r * (0.18 + 0.11)
        });
        assert_near(glints.sum(), web["glints"].as_f64().unwrap(), 1.);
    }
}

#[test]
fn verges_and_bridges_follow_the_web() {
    let web = web();
    for patch in list(&web["patches"]) {
        let patch_of = |name: &str| numbers(&patch[name]);
        let ring: Vec<_> = patch_of("ring").iter().map(|&v| v as f32).collect();
        let edges = verge::edges(&[], &ring, |_| true);
        let points: Vec<_> = edges.iter().flat_map(|(edge, _)| edge).collect();
        let sum = |axis: usize| {
            points
                .iter()
                .map(|(at, out)| at[axis] + 2. * out[axis])
                .sum()
        };
        assert_eq!(points.len() as u64, patch["points"], "{ring:?}");
        for (axis, wanted) in patch_of("sums").into_iter().enumerate() {
            assert_near(sum(axis), wanted, 0.01);
        }
    }
    for (name, game) in towns() {
        let web = &web["towns"][name];
        let (strips, junctions, bridges) = {
            let sim = &game.0.lock().unwrap().sim;
            (
                sim.pavement(true),
                sim.junctions_for_view(true),
                sim.bridges(),
            )
        };
        let edges = verge::edges(&strips, &junctions, |_| true);
        let points: Vec<_> = edges.iter().flat_map(|(edge, _)| edge).collect();
        assert_eq!(points.len() as u64, web["verge"]["points"], "{name}");
        let sum: f64 = points.iter().map(|(at, _)| at[0] + at[1]).sum();
        assert_near(sum, web["verge"]["sum"].as_f64().unwrap(), 1.);

        // The web lays one coat for each bridge.
        let coats = verge::bridges(&bridges);
        let wanted = list(&web["bridges"]);
        let measure = |colour: u32, alpha: f64, line: bool| {
            let web: f64 = wanted
                .iter()
                .filter(|coat| {
                    (coat[0] == "stroke") == line && coat[1] == colour && coat[2] == alpha
                })
                .map(|coat| coat[5].as_f64().unwrap())
                .sum();
            let mine: f64 = coats
                .iter()
                .filter(|coat| {
                    (coat.kind == CoatKind::Line) == line
                        && coat.colour == Some(colour)
                        && coat.alpha == alpha as f32
                })
                .map(|coat| match coat.kind {
                    CoatKind::Line => total(coat),
                    _ => coat.shapes.iter().copied().map(f64::from).sum(),
                })
                .sum();
            assert_near(mine, web, 1.);
        };
        measure(theme::INK, 0.22, true);
        measure(theme::INK, 1., true);
        measure(theme::BRIDGE, 1., true);
        measure(theme::INK, 1., false);
    }
}

#[test]
fn trees_and_verges_follow_a_demolished_road_and_its_undo() {
    let game = towns()[1].1.clone();
    let read = || {
        let coats = game.roadside().coats;
        let shapes: Vec<_> = coats.into_iter().map(|coat| coat.shapes).collect();
        (game.standing_trees().trees, shapes)
    };
    let before = read();
    let road = (0..200)
        .find_map(|road| game.road_removal_by_id(road))
        .unwrap();
    assert!(game.remove_road(road.road, road.revision));
    let after = read();
    assert!(after.0.len() >= before.0.len());
    assert_ne!(after.1, before.1);
    assert!(game.undo());
    assert_eq!(read(), before);
}

#[test]
fn an_edit_works_out_only_the_verges_it_changes() {
    let game = towns()[2].1.clone();
    let shapes = |game: &Game| -> Vec<_> {
        let coats = game.roadside().coats;
        coats.into_iter().map(|coat| coat.shapes).collect()
    };
    let fresh = || game.0.lock().unwrap().verges.fresh;
    shapes(&game);
    let all = fresh();
    let road = (0..200)
        .find_map(|road| game.road_removal_by_id(road))
        .unwrap();
    assert!(game.remove_road(road.road, road.revision));
    // A town that opens in this state has nothing to go by.
    let opened = restore(game.save()).unwrap();
    assert_eq!(shapes(&game), shapes(&opened));
    let after = fresh();
    assert!(after * 10 < all, "{after} of {all} runs");
    shapes(&game);
    assert_eq!(fresh(), 0);
}

#[test]
fn a_reading_says_which_roads_and_buildings_it_was_made_from() {
    let game = towns()[1].1.clone();
    let read = || {
        let (version, side, trees) = (
            game.scenery_version(),
            game.roadside(),
            game.standing_trees(),
        );
        assert_eq!((side.roads, trees.version), (version.roads, version));
        let map = game.map();
        assert_eq!(
            (map.revision, map.building_changes),
            (version.edits, version.buildings)
        );
        version
    };
    let start = read();
    // An edit that moves no road.
    let area = r#"[{"id":1,"name":"West","parent":0,"market":1,"cells":[[-1,2]]}]"#;
    assert!(game.set_areas(area.into(), start.edits).is_empty());
    let named = read();
    assert!(named.edits > start.edits);
    assert_eq!(
        (named.roads, named.buildings),
        (start.roads, start.buildings)
    );

    let road = (0..200)
        .find_map(|road| game.road_removal_by_id(road))
        .unwrap();
    assert!(game.remove_road(road.road, road.revision));
    let cut = read();
    assert!(cut.roads > start.roads);
    // The road is back, but a reading from in between is still told apart.
    assert!(game.undo());
    let back = read();
    assert!(back.roads > cut.roads && back.edits > cut.edits);
}

#[test]
fn a_design_picks_one_of_eight_looks() {
    let looks: Vec<_> = (0..64).map(|i| lot_look(i * 101, 0.).seed).collect();
    assert!((0..8).all(|seed| looks.contains(&seed)));
    let turned = lot_look(-5, std::f32::consts::TAU);
    assert_eq!(lot_look(-5, 0.), turned);
}

#[test]
fn a_roof_is_as_light_as_on_the_web() {
    for sample in list(&web()["lights"]) {
        let [facing, front, side] = numbers(sample)[..] else {
            panic!()
        };
        let look = lot_look(0, facing as f32);
        assert_eq!(
            [look.front, look.side].map(f64::from),
            [front, side],
            "{facing}"
        );
    }
}

/// For each kind, colour and width, how many numbers its shapes have and
/// what they add up to.
type Totals = std::collections::BTreeMap<String, [f64; 2]>;

fn count(totals: &mut Totals, coat: &Coat) {
    let colour = coat.colour.unwrap();
    let mut add = |kind: &str, width: f64, values: &[f32]| {
        let width = (width * 1000.).round() / 1000.;
        let total = totals.entry(format!("{kind},{colour},{width}"));
        let total = total.or_default();
        total[0] += values.len() as f64;
        total[1] += values.iter().copied().map(f64::from).sum::<f64>();
    };
    match coat.kind {
        CoatKind::Fill => {
            for shape in outlines(coat) {
                add("fill", 0., shape.as_flattened());
            }
        }
        CoatKind::Dots => add("fill", 0., &coat.shapes),
        CoatKind::Line => {
            for mut line in outlines(coat) {
                // The web closes the outline of a patch by itself.
                if line.len() > 2 && line.first() == line.last() {
                    line.pop();
                }
                add("stroke", coat.width.into(), line.as_flattened());
            }
        }
        CoatKind::Triangles => panic!("a deck has none"),
    }
}

/// Each surface: its width, two colours, height, A, B, and its points.
fn surfaces(deck: &decks::RaisedDeck) -> Vec<(&[f32], &[[f32; 2]])> {
    lines(&deck.surfaces, 8)
        .map(|line| (line.extra, line.points))
        .collect()
}

#[test]
fn raised_roads_have_the_coats_that_the_web_paints() {
    let web = web();
    assert_eq!(web["levelTint"], theme::LEVEL_TINT);
    assert_eq!(web["shade"], theme::SHADE);
    for (name, game) in towns() {
        let raised = game.raised_decks();
        assert_eq!(raised.roads, game.scenery_version().roads);
        for (i, level) in list(&web["towns"][name]["raised"]).iter().enumerate() {
            let deck = raised
                .decks
                .iter()
                .find(|deck| deck.level as usize == i + 1);
            let [mut shadow, mut pillars, mut body] = [const { Totals::new() }; 3];
            if let Some(deck) = deck {
                assert_near(
                    deck.shadow_alpha.into(),
                    level["alpha"].as_f64().unwrap(),
                    0.001,
                );
                deck.shadow.iter().for_each(|coat| count(&mut shadow, coat));
                for coat in &deck.coats {
                    count(
                        if coat.round_ends {
                            &mut pillars
                        } else {
                            &mut body
                        },
                        coat,
                    );
                }
                for (extra, points) in surfaces(deck) {
                    assert_eq!(
                        extra[1], extra[2],
                        "{name} has no change of speed on a ramp"
                    );
                    let shape = [&[points.len() as f32], points.as_flattened()].concat();
                    let width = f64::from(extra[0]);
                    count(&mut body, &Coat::line(shape, width, extra[1] as u32));
                }
                deck.joins.iter().for_each(|coat| count(&mut body, coat));
            }
            for (part, found) in [shadow, pillars, body].iter().enumerate() {
                let wanted: Totals = (list(&level["parts"][part]).iter())
                    .map(|row| {
                        (
                            row[0].as_str().unwrap().into(),
                            [1, 2].map(|k| row[k].as_f64().unwrap()),
                        )
                    })
                    .filter(|(_, [count, _])| *count > 0.)
                    .collect();
                assert_eq!(
                    found.keys().collect::<Vec<_>>(),
                    wanted.keys().collect::<Vec<_>>(),
                    "{name} {part}"
                );
                for (key, [count, sum]) in &wanted {
                    assert_eq!(found[key][0], *count, "{name} {part} {key}");
                    assert_near(found[key][1], *sum, 0.1);
                }
            }
        }
    }
}

#[test]
fn a_ramp_changes_level_halfway_and_blends_its_two_speeds() {
    // One straight road from the ground to the second level, 30 to 50 km/h.
    let road = [2., 0., 7., 30. / 3.6, 50. / 3.6, 0., 0., 0., 200., 0., 2.];
    let line = [2., 3., 0., 30. / 3.6, 30. / 3.6, 0., 0., 0., 200., 0., 2.];
    let decks = decks::decks(&[road, line].concat(), &[], 2);
    assert_eq!(
        decks.iter().map(|deck| deck.level).collect::<Vec<_>>(),
        [1, 2]
    );
    let ends = |deck: &decks::RaisedDeck| {
        let all = surfaces(deck);
        (all[0].1[0][0], all[all.len() - 1].1.last().unwrap()[0])
    };
    assert_eq!(ends(&decks[0]), (2., 150.));
    assert_eq!(ends(&decks[1]), (150., 200.));
    for (extra, _) in decks.iter().flat_map(surfaces) {
        let up = theme::mix(
            theme::road_colour(50. / 3.6),
            theme::LEVELS[2],
            theme::LEVEL_TINT,
        );
        assert_eq!(extra[1..3], [theme::LEVELS[0] as f32, up as f32]);
        assert_eq!(extra[4..], [0., 0., 200., 0.]);
    }
    // The line keeps the kind and speed that `TownMap.markings` has.
    assert_eq!(decks[1].lines[..], [2., 2., 30. / 3.6, 150., 0., 200., 0.]);
}

#[test]
fn the_phones_put_a_vehicle_on_the_deck_it_drives_on() {
    let starts = decks::deck_starts();
    assert_eq!(starts, [0.02, 1.5]);
    // A road from the ground to the top changes deck where the starts say.
    let road = [2., 0., 7., 10., 10., 0., 0., 0., 200., 0., 2.];
    let decks = decks::decks(&road, &[], starts.len() as u32);
    let begins = decks.iter().map(|deck| surfaces(deck)[0].1[0][0] / 100.);
    assert_eq!(begins.collect::<Vec<_>>(), starts);
}

#[test]
fn an_old_speed_limit_has_the_surface_that_the_web_gives_it() {
    let colour = |kmh: f32| theme::road_colour(kmh / 3.6);
    assert_eq!(colour(100.), colour(50.));
    assert_eq!(colour(40.), colour(30.));
    assert_ne!(colour(100.), colour(90.));
}
