//! The help of the web game, written for touch. See `app/src/help.ts`: a
//! topic keeps its name there, and leaves out what needs a mouse or keys.

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HelpEntry {
    pub name: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HelpTopic {
    pub title: String,
    pub entries: Vec<HelpEntry>,
}

/// Who an entry is for.
#[derive(Clone, Copy, PartialEq)]
enum For {
    All,
    /// Towns on a numbered map, which play by the newest rules.
    Numbered,
    /// The hamlet, the scenarios and old towns.
    Classic,
    /// An app that can tilt the map.
    Tilted,
}
use For::{All, Classic, Numbered, Tilted};

type Entry = (For, &'static str, &'static str);

const TOPICS: [(&str, &[Entry]); 6] = [
    (
        "Tools",
        &[
            (
                All,
                "Look",
                "With no tool open, tap a road, car, building or letter to inspect it. Tap the title of its card for details. Pick a resident to follow their trip.",
            ),
            (
                All,
                "Road",
                "Open Roads and pick a road. Tap to start, then tap to add each piece. Drag to draw one piece or trace a bend. Hold until the magnifier appears to aim the start. Red shows where a road cannot go. Done closes the tool.",
            ),
            (
                All,
                "Build",
                "Open Buildings and choose a card. Hold beside a road to preview the site, then lift to build. Tap another site for one more of the same kind.",
            ),
            (
                All,
                "Building preview",
                "Circles show how far noise or air pollution reaches. The estimate shows building satisfaction at this spot. Jobs, deliveries and traffic can change the score.",
            ),
            (
                All,
                "Move a building",
                "Tap the building, open its card and choose Move. Then tap its new site beside a road.",
            ),
            (
                All,
                "Junction",
                "Open Junctions and tap a ring. Preview improvements in Layouts. Choose Signs or Lights to set traffic rules, or Lanes to choose where each lane may go.",
            ),
            (
                All,
                "Layouts",
                "Open Roads and choose Layouts to add turn lanes, a roundabout or a motorway interchange. Drag from the centre to rotate an interchange, or use the rotation button to turn it by 1°. A straight highway sets the angle itself. Check the fit and tap Build. Locked interchanges can be previewed.",
            ),
            (
                All,
                "Buses",
                "Open Transport and choose New line. Tap streets in order to place stops, or tap an existing stop to share it. Workers can change buses once at a shared stop. Each stop reaches 100 m. The preview shows who gains or loses access to work. Tap a stop for the next arrivals in each direction, occupied seats and who is waiting for each destination.",
            ),
            (
                All,
                "Bus performance",
                "Open Lines, choose a line, then Bus performance. Compare seven days of trips, waits and missed connections. Stop pressure lists the stops where people are left behind.",
            ),
            (
                All,
                "Service schedule",
                "Choose Schedule on a line or Review while drawing one. Set the start hour and bus count for each period. Zero turns off pickups. Buses already carrying riders finish their trips. More buses shorten the gap until the minimum is reached. Choose 3, 4 or 5 periods to see Match demand. It uses your busiest hours to suggest counts. The line reserves its peak fleet and pays only for scheduled hours.",
            ),
            (
                All,
                "Towns & districts",
                "Open the menu and choose Towns & districts. Paint a town with a brush or drag a box between two corners. Switch to Pan to move the map. Save a town to add districts inside it. Each building belongs where its centre falls.",
            ),
            (
                All,
                "Markets",
                "Choose a speciality for each town or district. Gold dots show staffed shops with the right deliveries. A faster route can bring in shoppers from farther away. Compare workers and visits in the report. Check nearby homes for noise and air pollution before placing a business.",
            ),
            (
                Numbered,
                "Production",
                "Tap a producer. Assigned workers must arrive for their shift before a load can leave. More staff on site finish it faster. Work carries over between shifts. Check the commute, missing inputs, the exit and the route to a buyer.",
            ),
            (
                Numbered,
                "Shop capacity",
                "Shops can serve more customers when staff arrive. If a shift ends, shoppers already inside finish their visit. Tap a shop to check its free places before adding a bus to it.",
            ),
            (
                All,
                "City finances",
                "Open Town overview, then City finances. Compare daily income and bills with cash changes that include rewards and purchases. Occupied homes and fully supplied shops pay tax. Wider and raised roads cost more to maintain. The forecast uses current schedules, taxes and roads with recent earnings.",
            ),
            (
                Numbered,
                "Fleet and fares",
                "Each bus costs $800 to buy and $60 per full day in service. Riders pay $3 once, including a transfer. The town earns $3 in funding for a completed commute and $6 more if it reaches the last stop within twice the empty-road drive plus one hour. Five to ten direct commutes cover a bus for a day. Shoppers can ride to a shop and home, with one change each way. They pay fares and earn no funding. Move an empty bus between lines, or pause a line to make all its buses available. If money runs out, resume service when you can afford it. Open City finances in Town overview to check spending.",
            ),
            (
                Classic,
                "Fleet and fares",
                "Each bus costs $800 to buy and $60 per full day in service. Riders pay $3 once, including a transfer. The town earns $3 in funding for a completed ride and $6 more if it reaches the last stop within twice the empty-road drive plus one hour. Five to ten direct trips cover a bus for a day. Move an empty bus between lines, or pause a line to make all its buses available. If money runs out, resume service when you can afford it. Open City finances in Town overview to check spending.",
            ),
            (
                All,
                "Copy area",
                "Open Roads, then Tools, and choose Copy area. Drag a box or tap two corners to copy whole road segments and plots. Switch Roads or Buildings off to leave them out.",
            ),
            (
                All,
                "Cut",
                "Remove the selection and keep its layout. Residents leave when buildings come down. Undo restores the layout.",
            ),
            (
                All,
                "Paste",
                "Tap or drag to preview the copy, then tap Paste. Repeat to place more. Each paste uses the road budget and building cards.",
            ),
            (
                All,
                "Bulldoze",
                "Open Roads and choose Bulldoze. Tap a building or road, check the highlight and tap Remove. To cut away part of a road, open Roads, then Tools, and choose Small brush or Large brush. Drag over the road, then tap Cut.",
            ),
            (
                Numbered,
                "Tiles",
                "Open Town overview, then Map tiles. Tap a tile beside your land to scout it, with or without a token. See the terrain and the places where a building fits, and tap a place to find it on the map. Unlock tile spends a token. You can swap an empty outer tile for another one, and Undo takes a swap back.",
            ),
            (
                Classic,
                "Tiles",
                "Open Town overview, then Map tiles. Tap a tile with a plus to spend a token on it.",
            ),
            (
                All,
                "Clear traffic",
                "Open Roads, then Tools, and choose Clear traffic. Drag over vehicles and tap Clear. Roads and buildings stay in place.",
            ),
        ],
    ),
    (
        "Map and gestures",
        &[
            (
                All,
                "Pan",
                "Drag with one finger. With a tool open, drag with two fingers.",
            ),
            (All, "Zoom", "Pinch with two fingers, with any tool."),
            (
                Tilted,
                "Rotate",
                "Tap 3D for a tilted map. Twist two fingers to turn it and slide them up or down to tilt. Tap the compass for exact angles.",
            ),
            (
                All,
                "Magnifier",
                "Hold still with a tool open to see the ground under your finger, then slide to aim. A second finger cancels the stroke and moves the map.",
            ),
            (
                All,
                "Step back",
                "Back or Cancel drops the pin or the preview. Close returns to play.",
            ),
            (
                All,
                "Undo",
                "Take back the last edit, including a whole stroke. While you draw a bus line, Undo takes back a stop.",
            ),
            (All, "Redo", "Repeat an edit you undid."),
            (
                All,
                "Pause",
                "Tap Play or Pause for the clock. Tap the speed to go from 2× to 4× and 8×. The clock also stops while you edit.",
            ),
            (
                All,
                "Mute",
                "Open the menu, then Settings, to mute the game or change its volume.",
            ),
            (
                All,
                "Help",
                "Choose Show hints again to bring back the guide beside the level on the map.",
            ),
            (
                All,
                "Drive to work across two blocks",
                "Place a home and workplace on different street sections. A resident must finish a drive through a junction to work. A long street alone does not count.",
            ),
        ],
    ),
    (
        "Drawing roads",
        &[
            (
                All,
                "Road options",
                "Tap the sliders beside Done for curves, snapping, bus lanes and traffic direction.",
            ),
            (
                All,
                "Snap",
                "Line up roads with nearby roads and junctions. Switch Snapping off to aim freely.",
            ),
            (
                All,
                "Highways",
                "Choose the speed and lanes. Choose Both ways to draw a divided highway. Tap either road at the end of an interchange to extend both. Choose One side for a single one-way road.",
            ),
            (
                All,
                "Exit and entrance",
                "Choose Add exit or Add entrance, then tap a highlighted highway edge. Follow the arrows for an exit or start behind the merge for an entrance. Tap or drag to adjust the free end, then tap Build.",
            ),
            (
                All,
                "Smooth taps",
                "Tap ahead to follow the incoming street. Turn off Smooth turns on tap for straight taps.",
            ),
            (
                All,
                "Curve shape",
                "Switch between a short turn with a straight end and one wide curve.",
            ),
            (
                All,
                "Hold radius",
                "Lock the curve radius while drawing. Use minus and plus to change it.",
            ),
            (
                All,
                "Bridges",
                "Tap Ground, L1 or L2 beside the map to set the height of the next road point. Raised roads open at a later level.",
            ),
            (
                All,
                "Flip one-way",
                "Choose Reverse traffic before building the first piece.",
            ),
            (
                All,
                "Slip lane",
                "Draw a one-way ramp at a shallow angle from the right side of a road. Switch Add slip lane on for a lane to slow down or speed up. For a four-way roundabout, open Roads, then Tools, and choose Roundabout slips. It shows once the town can build slip roads. Tap the centre to preview all missing turns, then tap Build to add them together.",
            ),
        ],
    ),
    (
        "Advanced roads",
        &[
            (
                All,
                "Grid",
                "Choose a block size. Tap a corner, the end of the first side, then the opposite edge. Back removes one pin.",
            ),
            (
                All,
                "Parallel",
                "Choose a spacing. Tap beside a road on the side you want, then tap Build.",
            ),
            (
                All,
                "Upgrade",
                "Pick a road type and tap or drag over roads. Drag to set one-way traffic direction or tap a matching one-way road to reverse it.",
            ),
            (
                All,
                "Add lane",
                "Drag along a kerb, or tap the start and the end. Check the highlighted stretch and price, then tap Build. Leave gaps for short bus lanes. Undo removes the widening.",
            ),
            (
                All,
                "Remove lane",
                "Open Roads, then Tools, and choose Remove lane. Tap the edge of a street or highway to preview the lane that goes, then tap Remove.",
            ),
            (
                All,
                "Bus lane",
                "Choose Bus lanes in Road options to reserve the kerb of a new road. To convert a lane, choose Paint bus lane and tap or drag on one side. Start on a bus lane to reopen it. Leave a lane for other traffic. No bus lanes on highways or roundabouts.",
            ),
            (
                All,
                "Bus turns and stops",
                "A blue sign marks the start. Buses favour these lanes and merge back at the end. Place a stop on the lane for a kerbside shelter. Cars and freight turn from the next lane and may cross for driveways. Manual lane connections still apply.",
            ),
            (
                All,
                "Reshape",
                "Drag a ground road to bend it or a junction to move it. For a precise move, tap to pin it, then tap the destination. Occupied driveways must still reach the road.",
            ),
        ],
    ),
    (
        "Junctions",
        &[
            (
                All,
                "Lane connections",
                "Pick an incoming lane, then tap an exit to add or remove a turn.",
            ),
            (
                All,
                "Traffic lights",
                "Turn lights on, then edit the phases and green times.",
            ),
            (
                All,
                "Stop and yield signs",
                "Pick the direction traffic comes from, then choose None, Yield or Stop.",
            ),
            (
                All,
                "Priority road",
                "Give a road priority from end to end. Crossing roads give way.",
            ),
        ],
    ),
    (
        "Map layers",
        &[
            (
                All,
                "Choose a layer",
                "Tap Layers and pick a reading. The key stays on the map while you play. Tap × in the key to clear the map.",
            ),
            (
                All,
                "Filter the map",
                "Select a colour in the key to show just those matches. Find next takes you to each in turn. Select the colour again to show everything.",
            ),
            (
                All,
                "Map readings",
                "With no tool open, hold a finger still on a building, road, junction or bus stop. A label tells you about it, with the reading of the map layer that is on. Lift the finger to put it away.",
            ),
            (
                All,
                "Statistics",
                "Open Statistics from Layers or Town overview. Move the time control to compare the same half hour across all six charts.",
            ),
            (
                All,
                "Traffic flow",
                "See seconds lost per lane. Tap a road for queues and recent delays.",
            ),
            (
                All,
                "Congestion",
                "Compare travel time on the slowest lane with driving at the limit. A value of 2 means twice as long.",
            ),
            (
                All,
                "Logistics",
                "Check freight routes for delays. Tap a shop to see which goods it needs. Medium and large shops order each product separately.",
            ),
            (
                All,
                "Bus demand",
                "Estimated reach shows which workers can get to work by bus, directly or with one change. Larger circles (homes) and squares (jobs) mean more workers. Choose No link and Find next to trace one commute at a time, busiest first. Commuting now counts workers walking, driving or aboard a bus. Zoom in for individual buildings.",
            ),
            (
                All,
                "Lane usage",
                "Count vehicles on each lane right now. A quiet lane may still carry many trips.",
            ),
            (
                All,
                "Trip access",
                "Check for routes to the places a building needs. A route can exist before anyone arrives.",
            ),
            (
                Numbered,
                "Noise",
                "Traffic and businesses near a home make noise. Inspect a home for measured passes and nearby businesses. Route trucks around homes while keeping buyers supplied.",
            ),
            (
                Classic,
                "Noise",
                "See how much noise reduces satisfaction at each home.",
            ),
            (
                Numbered,
                "Air pollution",
                "Nearby sources add together. Industrial sites emit less when idle. Inspect a home to find its largest source and leave more space when building.",
            ),
            (
                Classic,
                "Air pollution",
                "See how much polluted air reduces satisfaction at each home.",
            ),
            (
                All,
                "Happiness",
                "Compare resident happiness across homes. A building's card shows satisfaction based on its needs. Scores are provisional while trip data is missing.",
            ),
        ],
    ),
];

/// The help for a town, with only the entries that have every word of
/// `search`. `numbered` is `Game.generated_play`. `tilted` is for an app
/// with a 3D map.
#[uniffi::export]
pub fn help_topics(numbered: bool, tilted: bool, search: String) -> Vec<HelpTopic> {
    let search = search.to_lowercase();
    let words: Vec<_> = search.split_whitespace().collect();
    let topics = TOPICS.iter().map(|&(title, entries)| {
        let shown = entries.iter().filter(|&&(who, name, detail)| {
            let here = match who {
                All => true,
                Numbered => numbered,
                Classic => !numbered,
                Tilted => tilted,
            };
            let text = format!("{title} {name} {detail}").to_lowercase();
            here && words.iter().all(|word| text.contains(word))
        });
        HelpTopic {
            title: title.into(),
            entries: shown
                .map(|&(_, name, detail)| HelpEntry {
                    name: name.into(),
                    detail: detail.into(),
                })
                .collect(),
        }
    });
    topics.filter(|topic| !topic.entries.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{classic_town, money::Finances, words::dollars};

    fn names(numbered: bool, tilted: bool, search: &str) -> Vec<String> {
        let topics = help_topics(numbered, tilted, search.into()).into_iter();
        topics
            .flat_map(|topic| topic.entries)
            .map(|entry| entry.name)
            .collect()
    }

    #[test]
    fn each_town_gets_one_entry_of_a_name() {
        for numbered in [false, true] {
            let mut all = names(numbered, true, "");
            let shown = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), shown);
            assert_eq!(all.contains(&"Production".into()), numbered);
            assert_eq!(all.contains(&"Shop capacity".into()), numbered);
        }
        assert_eq!(
            names(true, true, "").len(),
            names(true, false, "").len() + 1
        );
    }

    #[test]
    fn a_search_needs_every_word_in_any_order() {
        assert_eq!(names(true, true, "  RADIUS hold "), ["Hold radius"]);
        assert_eq!(names(false, false, "compass"), [""; 0]);
        // The name of a topic finds all of it.
        let layers = help_topics(false, false, "map layers".into());
        assert_eq!(layers[0].title, "Map layers");
        assert_eq!(layers[0].entries.len(), 13);
        assert!(names(true, true, "zeppelin").is_empty());
    }

    /// Only a numbered town can scout a tile. The button has its name in
    /// `LandScout::unlock`.
    #[test]
    fn a_numbered_town_reads_how_to_scout_a_tile() {
        let tiles = |numbered| {
            let help = help_topics(numbered, false, "tiles token".into());
            help[0].entries[0].detail.clone()
        };
        assert!(tiles(true).contains("scout") && tiles(true).contains("Unlock tile spends"));
        assert!(!tiles(false).contains("scout"));
        for numbered in [false, true] {
            assert!(tiles(numbered).starts_with("Open Town overview, then Map tiles."));
        }
    }

    /// Both phones show these names: the tabs and tools of Roads, and the
    /// button that confirms.
    #[test]
    fn road_entries_name_what_the_player_taps() {
        let topics = help_topics(true, true, String::new());
        let entries: Vec<_> = topics.iter().flat_map(|topic| &topic.entries).collect();
        for (name, taps) in [
            ("Layouts", vec!["Open Roads and choose Layouts"]),
            (
                "Bulldoze",
                vec!["Roads, then Tools", "Small brush", "Large brush", "tap Cut"],
            ),
            ("Service schedule", vec!["periods to see Match demand"]),
            (
                "Remove lane",
                vec!["Roads, then Tools", "Remove lane", "tap Remove"],
            ),
            (
                "Slip lane",
                vec!["Roads, then Tools", "Roundabout slips", "tap Build"],
            ),
        ] {
            let entry = entries.iter().find(|entry| entry.name == name);
            let detail = &entry.unwrap_or_else(|| panic!("no entry {name}")).detail;
            for tap in taps {
                assert!(detail.contains(tap), "{name}: {tap}");
            }
        }
    }

    #[test]
    fn no_entry_asks_for_a_mouse_or_a_key() {
        for numbered in [false, true] {
            for entry in help_topics(numbered, true, String::new())
                .into_iter()
                .flat_map(|topic| topic.entries)
            {
                let text = format!("{} {}", entry.name, entry.detail).to_lowercase();
                for word in [
                    "click", "mouse", "hover", "press ", "shortcut", "scroll", "tab ",
                ] {
                    assert!(!text.contains(word), "{word} in {}", entry.name);
                }
            }
        }
    }

    #[test]
    fn the_prices_of_buses_are_those_of_the_game() {
        let game = classic_town(None).unwrap();
        let f = Finances::read(&game.0.lock().unwrap().sim);
        for numbered in [false, true] {
            let help = help_topics(numbered, false, "each bus costs".into());
            let text = &help[0].entries[0].detail;
            for part in [
                format!("costs {} to buy", dollars(f.price)),
                format!("{} per full day", dollars(f.daily)),
                format!("pay {} once", dollars(f.fare)),
                format!("earns {} in funding", dollars(f.base_funding)),
                format!("{} more", dollars(f.funding - f.base_funding)),
            ] {
                assert!(text.contains(&part), "{part}");
            }
        }
    }
}
