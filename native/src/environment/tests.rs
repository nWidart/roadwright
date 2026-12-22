//! The numbers here come from running the TypeScript field and its painter
//! on the same sources.
use super::*;

/// x, y, air strength and radius, noise strength and radius.
const SOURCES: [f32; 18] = [
    100., 120., 0.375, 160., 0.25, 90., 180., 150., 0.3, 120., 0., 0., 260.5, 60.25, 0., 0., 0.2,
    110.,
];
/// Strength, radius, count, then a point for each.
const ROADS: [f32; 16] = [
    0.125, 31.5, 3., 0., 200., 150., 210., 300., 180., 0.22, 34., 2., 150., 0., 160., 220.,
];
const PIXELS: [(usize, usize); 10] = [
    (191, 191),
    (100, 150),
    (150, 140),
    (230, 190),
    (60, 240),
    (300, 250),
    (260, 120),
    (180, 60),
    (210, 200),
    (290, 160),
];

/// The chosen pixels, how many are painted, and a sum over all of them.
fn picture(mode: FieldMode, proposal: Option<(f32, f32, usize)>) -> ([[u8; 4]; 10], usize, u64) {
    let frame = frame(0., 10., 300., 210.).unwrap();
    assert_eq!(
        (frame.left, frame.top, frame.step * SIZE as f64),
        (-37.5, -77.5, 375.)
    );
    let from = proposal.map(|_| FieldPlace { x: 100., y: 120. });
    let roads: &[f32] = if mode == FieldMode::Air { &[] } else { &ROADS };
    let (mut air, mut noise) = field(SIZE, frame, &SOURCES, roads, from);
    if let Some((x, y, model)) = proposal {
        let at = (
            (f64::from(x) - frame.left) / frame.step - 0.5,
            (f64::from(y) - frame.top) / frame.step - 0.5,
        );
        let spec = potential(model).unwrap();
        point((&mut air, &mut noise), SIZE, at, frame.step, &spec);
    }
    let pixels: Vec<_> = (0..SIZE * SIZE)
        .map(|i| {
            colour(
                if mode == FieldMode::Noise { 0. } else { air[i] },
                if mode == FieldMode::Air { 0. } else { noise[i] },
            )
        })
        .collect();
    let painted = pixels.iter().filter(|p| p[3] > 0);
    let sum = painted
        .clone()
        .map(|&[r, g, b, a]| u64::from(r) + 3 * u64::from(g) + 5 * u64::from(b) + 7 * u64::from(a))
        .sum();
    (
        PIXELS.map(|(x, y)| pixels[y * SIZE + x]),
        painted.count(),
        sum,
    )
}

#[test]
fn every_pixel_matches_the_web_painter() {
    assert_eq!(
        picture(FieldMode::Air, None),
        (
            [
                [255, 30, 20, 200],
                [255, 53, 20, 195],
                [255, 50, 20, 196],
                [255, 30, 20, 200],
                [255, 73, 20, 189],
                [255, 105, 20, 174],
                [255, 157, 20, 110],
                [255, 163, 20, 97],
                [255, 30, 20, 200],
                [255, 139, 20, 141]
            ],
            90827,
            158680050
        )
    );
    assert_eq!(
        picture(FieldMode::Noise, None),
        (
            [
                [74, 13, 205, 200],
                [127, 58, 231, 166],
                [122, 54, 228, 172],
                [143, 71, 238, 137],
                [170, 94, 252, 35],
                [138, 67, 236, 148],
                [105, 40, 220, 187],
                [120, 52, 228, 174],
                [87, 24, 211, 196],
                [99, 34, 217, 190]
            ],
            83434,
            210962966
        )
    );
    // Moving the first source away and showing model 4 in a new place.
    assert_eq!(
        picture(FieldMode::Both, Some((210., 140., 4))),
        (
            [
                [172, 22, 105, 200],
                [0, 0, 0, 0],
                [255, 183, 20, 44],
                [227, 41, 51, 197],
                [0, 0, 0, 0],
                [215, 73, 75, 185],
                [107, 40, 218, 187],
                [120, 52, 228, 174],
                [182, 23, 95, 200],
                [124, 34, 176, 194]
            ],
            79646,
            178875305
        )
    );
}

// The same towns and answers as app/test/environment-field.test.mjs.
#[test]
fn sources_add_up_but_a_bend_in_a_street_does_not() {
    let sample = |sources: &[f32], roads: &[f32], from| {
        let frame = Frame {
            left: -20.5,
            top: -20.5,
            step: 1.,
        };
        let (air, noise) = field(41, frame, sources, roads, from);
        move |x: i32, y: i32| {
            let i = ((y + 20) * 41 + x + 20) as usize;
            (air[i], noise[i])
        }
    };
    let read = sample(&[0., 0., 0.375, 16., 0.25, 8.], &[], None);
    assert_eq!(read(4, 0), (0.375, (0.25f64 * 20. / 27.) as f32));
    assert_eq!(read(6, -8), (0.1875, 0.));
    assert_eq!(read(16, 0), (0., 0.));
    let two = [-1., 0., 0.75, 16., 0.25, 8., 1., 0., 0.5, 16., 0.5, 8.];
    assert_eq!(sample(&two, &[], None)(0, 0), (0.45, 0.35));
    let read = sample(
        &[10., 0., 0., 0., 0.125, 4.],
        &[
            0.25, 8., 4., -10., 0., 10., 0., 10., 0., 10., 16., 0.25, 4., 2., -15., 15., -12., 15.,
        ],
        None,
    );
    for ((x, y), noise) in [
        ((10, 0), 0.35),
        ((0, 5), 0.125),
        ((10, 15), 0.25),
        ((-13, 15), 0.25),
        ((-5, 12), 0.),
    ] {
        assert_eq!(read(x, y), (0., noise));
    }
    let far = [-10., 0., 1., 8., 1., 8., 10., 0., 1., 8., 1., 8.];
    let read = sample(&far, &[], Some(FieldPlace { x: -10., y: 0. }));
    assert_eq!((read(-10, 0), read(10, 0)), ((0., 0.), (0.45, 0.35)));
}

#[test]
fn the_detail_reads_as_the_web_writes_it() {
    assert_eq!(
        emissions(&SOURCES, 100., 120.).unwrap(),
        "Air 38% · 160 m / Noise 25% · 90 m"
    );
    assert_eq!(emissions(&SOURCES, 180., 150.).unwrap(), "Air 30% · 120 m");
    assert_eq!(emissions(&SOURCES, 1., 1.), None);
}

fn town() -> Game {
    let mut sim = Sim::new();
    sim.set_free_build(true);
    sim.set_deck_enabled(false);
    sim.road_click(400., 500., 6., false, true, 50. / 3.6);
    assert!(sim.road_click(650., 500., 6., false, true, 50. / 3.6));
    Game::with(sim)
}

#[test]
fn the_field_is_painted_only_where_the_town_has_one() {
    let mill = Model::SteelMill.index() as u32;
    let game = town();
    let field = |mode, proposal| game.environment_field(350., 400., 700., 600., mode, proposal);
    assert!(game.building_site(460., 525., mill, None, true).allowed);
    // The old rules draw circles instead.
    assert!(field(FieldMode::Air, None).is_none());
    assert_eq!(game.environment_revision(FieldMode::Air), 0);
    game.0.lock().unwrap().sim.set_deck_enabled(true);
    game.0.lock().unwrap().sim.set_generated_play(true);
    let revision = game.environment_revision(FieldMode::Air);
    let air = field(FieldMode::Air, None).unwrap();
    assert_eq!(air.revision, revision);
    assert_eq!(air.rgba.len(), 4 * 384 * 384);
    assert_eq!(air.hint, "Amber to red · air pollution up to 45%");
    assert!(air.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    // Alpha is multiplied in, so no colour is above it.
    assert!(
        air.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3].iter().all(|c| *c <= p[3]))
    );

    let ground = air.ground;
    assert!(field_covers(ground, 350., 400., 700., 600.));
    assert!(field_covers(ground, 360., 410., 710., 610.));
    assert!(!field_covers(ground, 450., 400., 800., 600.));
    assert!(!field_covers(ground, 450., 450., 550., 500.));

    let plot = game.building_target(460., 525.).unwrap().plot;
    let words = game.emissions_now(plot.x, plot.y).unwrap();
    assert!(words.starts_with("Emissions now · Air "), "{words}");
    let away = FieldProposal {
        x: 600.,
        y: 525.,
        model: mill,
        from: Some(FieldPlace {
            x: plot.x,
            y: plot.y,
        }),
    };
    let moved = field(FieldMode::Air, Some(away)).unwrap();
    assert_ne!(moved.rgba, air.rgba);
    // Back to the town alone, from the kept ground.
    assert_eq!(field(FieldMode::Air, None).unwrap().rgba, air.rgba);
    assert_eq!(field(FieldMode::Both, None).unwrap().hint, "");
    assert!(game.undo());
    assert_ne!(game.environment_revision(FieldMode::Air), revision);
    assert_eq!(
        field(FieldMode::Air, None).unwrap().hint,
        "No air pollution sources in town yet."
    );
    for (left, right) in [(700., 350.), (f32::NAN, 700.), (0., 1e9)] {
        let mode = FieldMode::Air;
        assert!(
            game.environment_field(left, 400., right, 600., mode, None)
                .is_none()
        );
    }
}

#[test]
fn a_model_tells_what_it_gives_off_at_full_work() {
    let spec = building_potential(4).unwrap();
    assert_eq!(
        (spec.air, spec.air_radius, spec.noise, spec.noise_radius),
        (0.04, 54., 0.09, 50.)
    );
    assert_eq!(building_potential(u32::MAX), None);
}

/// Times the field on a save. Give its path in `ROADWRIGHT_SAVE`, then run
/// `cargo test --release -p roadwright-native field_timing -- --ignored --nocapture`.
#[test]
#[ignore = "A measurement, for a release build"]
fn field_timing() {
    let path = std::env::var("ROADWRIGHT_SAVE").expect("Give the path of a save.");
    let mut sim = Sim::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    // A level playtest keeps the old rules. The field needs the new ones.
    sim.set_deck_enabled(true);
    sim.set_generated_play(true);
    let game = Game::with(sim);
    // Let the traffic of the last minute build up.
    game.advance(900);
    let median = |run: &mut dyn FnMut()| {
        let mut times: Vec<_> = (0..21)
            .map(|_| {
                game.advance(1);
                let start = std::time::Instant::now();
                run();
                start.elapsed().as_secs_f64() * 1000.
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let buildings = game.map().buildings;
    let plots = buildings.as_chunks::<6>().0;
    let side = |at: usize| {
        let all = plots.iter().map(|b| b[at]);
        (
            all.clone().fold(f32::INFINITY, f32::min),
            all.fold(f32::NEG_INFINITY, f32::max),
        )
    };
    let ((left, right), (top, bottom)) = (side(0), side(1));
    let (x, y) = ((left + right) / 2., (top + bottom) / 2.);
    println!("{} buildings, median of 21 in ms", plots.len());
    for (name, [left, top, right, bottom]) in [
        ("whole town", [left, top, right, bottom]),
        ("400 by 800 m", [x - 200., y - 400., x + 200., y + 400.]),
    ] {
        for (layer, mode) in [
            ("air", FieldMode::Air),
            ("noise", FieldMode::Noise),
            ("both", FieldMode::Both),
        ] {
            let paint = |proposal| {
                assert!(
                    game.environment_field(left, top, right, bottom, mode, proposal)
                        .is_some()
                );
            };
            let fresh = median(&mut || paint(None));
            let mut at = x;
            // The ground is painted before each of these, as on a drag.
            let mut times = Vec::new();
            for _ in 0..21 {
                paint(None);
                at += 1.;
                let start = std::time::Instant::now();
                paint(Some(FieldProposal {
                    x: at,
                    y,
                    model: 4,
                    from: None,
                }));
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
            times.sort_by(f64::total_cmp);
            println!("{name}, {layer}: new {fresh:.2}, drag {:.2}", times[10]);
        }
    }
    for (layer, mode) in [("air", FieldMode::Air), ("noise", FieldMode::Noise)] {
        let ask = median(&mut || {
            std::hint::black_box(game.environment_revision(mode));
        });
        println!("asking whether the {layer} changed: {ask:.3}");
    }
}
