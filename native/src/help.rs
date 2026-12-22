//! The reference that Help shows: the topics of `app/src/help.ts`, told for a
//! finger on a phone. The phones name their buttons alike, so they share the
//! words.
use crate::Game;

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct HelpTopic {
    pub title: String,
    pub entries: Vec<HelpEntry>,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct HelpEntry {
    pub name: String,
    pub detail: String,
}

type Entries = &'static [(&'static str, &'static str)];

const TOOLS: Entries = &[
    (
        "Look around",
        "With no tool open, tap a road, car, building or letter to inspect it. Pick a resident to see their day, then tap Follow to keep the map on their trip.",
    ),
    (
        "Roads",
        "Tap a start, then tap to add each piece. Drag to draw one piece. Hold before you slide to aim the start under the magnifier. Back drops the pin. Done closes the tool.",
    ),
    (
        "Buildings",
        "Choose a building card. Hold beside a road and slide to see where it would go, then lift to place it.",
    ),
];

const PREVIEW: (&str, &str) = (
    "Building preview",
    "Solid red circles show air pollution. Dashed purple circles show noise. The estimate shows building satisfaction at this spot. Deductions are in points. Jobs, deliveries and traffic can change the score.",
);

const GENERATED_PREVIEW: (&str, &str) = (
    "Building preview",
    "Red shows air pollution and purple shows estimated noise. Moving a building previews its full potential at the new spot. Open Air pollution or Noise in Layers to see one effect at a time.",
);

const TOWN: Entries = &[
    (
        "Move a building",
        "Tap the building, choose Move, then tap its new site beside a road.",
    ),
    (
        "Junctions",
        "Tap a ringed junction to open its panel. Preview improvements in Layouts, or set lights, signs, priority and lanes.",
    ),
    (
        "Layouts",
        "Open Roads, then Layouts, for turn lanes, roundabouts and motorway interchanges. Tap the map to preview. Drag from the centre to rotate an interchange, or turn it by 1° with the rotation button. A straight highway sets the angle. Check the fit and tap Build. Locked interchanges can be previewed.",
    ),
    (
        "Buses",
        "Open Transport and choose New line. Tap streets in order to place stops, or tap an existing stop to share it. Workers can change buses once at a shared stop. Each stop reaches 100 m. The review shows who gains or loses access to work. Open a line for its trips, waits and missed connections over seven days. Tap a stop for the next arrivals, occupied seats and who is waiting for each destination.",
    ),
    (
        "Service schedule",
        "Open a line, then Fleet and schedule. Set the start hour and the buses or the gap for each period. Zero buses turns off pickups. Buses already carrying riders finish their trips. More buses shorten the gap until the minimum is reached. Match demand uses your busiest hours to suggest counts. The line reserves its peak fleet and pays only for scheduled hours.",
    ),
    (
        "Towns & districts",
        "Open Menu, then Towns & districts. Paint a town with a brush or drag a Box between two corners. Choose Pan or use two fingers to move the map. Save a town to pin its name on the map and add districts inside it. Each building belongs where its centre falls.",
    ),
    (
        "Markets",
        "Choose a speciality for each town or district. Gold dots show staffed shops with the right deliveries. A faster route can bring in shoppers from farther away. Compare workers and visits in the area’s report. Check nearby homes for noise and air pollution before placing a business.",
    ),
];

const PRODUCTION: Entries = &[
    (
        "Production",
        "Tap a producer to inspect it. Assigned workers must arrive for their shift before a load can leave. More staff on site finish it faster. Work carries over between shifts. Check the commute, missing inputs, the exit and the route to a buyer.",
    ),
    (
        "Shop capacity",
        "Shops can serve more customers when staff arrive. If a shift ends, shoppers already inside finish their visit. Tap the shop to check its free places before adding a bus to a busy one.",
    ),
];

const MONEY: (&str, &str) = (
    "Town accounts",
    "Open Menu, Town overview, then Town accounts. Compare daily income and bills with cash changes that include rewards and purchases. Occupied homes and fully supplied shops pay tax. Wider and raised roads cost more to maintain. The forecast uses current schedules, taxes and roads with recent earnings.",
);

const EDITS: Entries = &[
    (
        "Copy area",
        "Open Roads, Tools, then Copy area. Drag a box or tap two corners to copy whole road segments and plots. Roads and Buildings choose what the box takes.",
    ),
    (
        "Cut",
        "Remove the selection and keep its layout. Residents leave when buildings come down. Undo restores the layout.",
    ),
    (
        "Paste",
        "Tap to preview a copy, then tap Paste. Repeat to place more. Each paste uses the road budget and building cards.",
    ),
    (
        "Bulldoze",
        "Tap a building or road, then tap Remove. In Roads, Tools, choose a brush to cut away part of a road.",
    ),
    (
        "Map tiles",
        "Open Menu, Town overview, then Map tiles. Tap a + to choose land next to your town.",
    ),
    (
        "Clear traffic",
        "Open Roads, Tools, then Clear traffic. Drag over vehicles. Roads and buildings stay in place. You cannot undo this.",
    ),
];

const MAP: Entries = &[
    (
        "Move the map",
        "Drag with one finger while no tool is drawing. With a tool, use two fingers. A second finger cancels the stroke you started.",
    ),
    (
        "Zoom",
        "Pinch with two fingers. Fit town, in Menu, brings the whole town back on screen.",
    ),
    (
        "Undo and Redo",
        "Undo takes back the last edit, including a whole brush stroke. Redo repeats an edit you undid.",
    ),
    (
        "Speed",
        "Tap Play or Pause to run or stop the clock. Tap the speed beside it to change it. The clock waits while you draw.",
    ),
    (
        "Sound",
        "Open Menu, then Settings, to mute the game or set each volume.",
    ),
    (
        "Hints",
        "Choose Show hints again below to bring back the hint beside your city level.",
    ),
    (
        "Drive to work across two blocks",
        "Place a home and workplace on different street sections. A resident must finish a drive through a junction to work. A long street alone does not count.",
    ),
];

const DRAWING: Entries = &[
    (
        "Road options",
        "While you draw, tap the sliders beside Done. The choices last until you tap Done.",
    ),
    (
        "Snapping",
        "Line up roads with nearby roads and junctions. Turn it off in Road options.",
    ),
    (
        "Smooth turns on tap",
        "Tap ahead to follow the incoming street. Turn this off for straight taps.",
    ),
    (
        "Curve from a road end",
        "Switch between a short turn with a straight end and one wide curve.",
    ),
    (
        "Hold radius",
        "Lock the curve radius while drawing. Use minus and plus to make it tighter or wider.",
    ),
    (
        "Bridges",
        "Choose Ground, L1 or L2 at the side of the map for the next road point. A ramp needs at least 40 m for each level.",
    ),
    (
        "Highways",
        "Choose the speed and lanes. Choose Both ways to draw a divided highway. Choose One side for a single one-way road.",
    ),
    (
        "Exit and entrance",
        "On the Highways tab, choose Add exit or Add entrance, then a highlighted highway edge. Follow the arrows for an exit or start behind the merge for an entrance. Tap or drag to adjust the free end, then tap Build.",
    ),
    (
        "Reverse traffic",
        "A one-way road runs the way you draw it. Turn on Reverse traffic in Road options before building the first piece.",
    ),
    (
        "Slip lanes",
        "Draw a one-way ramp at a shallow angle from the right side of a road. Add slip lane, in Road options, makes room to slow down or speed up. Roundabout slips, in Tools, previews all missing turns of a four-way roundabout.",
    ),
];

const ADVANCED: Entries = &[
    (
        "Grid",
        "Choose a block size. Tap a corner, the end of the first side, then the opposite edge. Back removes one pin.",
    ),
    (
        "Parallel",
        "Choose a spacing. Tap beside a road and slide to change sides, then tap Build.",
    ),
    (
        "Upgrade",
        "Pick a road type and tap or drag over roads. Drag to set one-way traffic direction or tap a matching one-way road to reverse it.",
    ),
    (
        "Add lane",
        "Open Tools and choose Add lane or Add bus lane. Tap each end along the kerb. Check the highlighted stretch and price, then tap Build. Leave gaps for short bus lanes. Undo removes the widening.",
    ),
    (
        "Bus lanes",
        "In Road options, reserve the kerb in the drawing direction or both ways. To convert a lane, choose Paint bus lane in Tools and drag on one side. Start on BUS to reopen it. Leave a lane for other traffic. No bus lanes on highways or roundabouts.",
    ),
    (
        "Bus turns and stops",
        "A blue sign marks the start. Buses favour these lanes and merge back at the end. Place a stop on the lane for a kerbside shelter. Cars and freight turn from the next lane and may cross for driveways. Manual lane connections still apply.",
    ),
    (
        "Reshape",
        "Drag a ground road to bend it or a junction to move it. For a precise move, tap to pin it, then tap the destination. Occupied driveways must still reach the road.",
    ),
];

const JUNCTIONS: Entries = &[
    (
        "Lane connections",
        "In Lanes, pick an incoming lane, then tap a destination to add or remove a turn.",
    ),
    (
        "Traffic lights",
        "In Lights, turn lights on or edit the phases and green times.",
    ),
    (
        "Stop and yield signs",
        "In Signs, pick where the traffic comes from, then None, Yield or Stop.",
    ),
    (
        "Priority road",
        "Turn it on to give a road priority from end to end. Crossing roads give way.",
    ),
];

const LAYERS: Entries = &[
    (
        "Map layers",
        "Tap Layers and pick one. Tap its title to fold the legend, or × to clear the map.",
    ),
    (
        "Filter the map",
        "Tap a colour in the legend to show just those matches. Find next takes you to each in turn. Tap the colour again to show everything.",
    ),
    (
        "Town statistics",
        "Open Town statistics from Layers or Town overview. Move the slider to compare the same half hour across all six charts. Map buttons return to current conditions.",
    ),
    (
        "Traffic flow",
        "See seconds lost per lane. Tap a road for queues and recent delays.",
    ),
    (
        "Congestion",
        "Compare travel time on the slowest lane with driving at the limit. A value of 2 means twice as long.",
    ),
    (
        "Logistics",
        "Check freight routes for delays. Tap a shop to see which goods it needs. Medium and large shops order each product separately.",
    ),
    (
        "Bus demand",
        "Estimated reach shows which workers can get to work by bus, directly or with one change. Larger circles (homes) and squares (jobs) mean more workers. Choose No link and Find next to trace one commute at a time, busiest first. Commuting now counts workers walking, driving or aboard a bus. Zoom in for individual buildings.",
    ),
    (
        "Lane usage",
        "Count vehicles on each lane right now. A quiet lane may still carry many trips.",
    ),
    (
        "Trip access",
        "Check for routes to the places a building needs. A route can exist before anyone arrives.",
    ),
];

const POLLUTION: Entries = &[
    (
        "Noise",
        "See how much noise reduces satisfaction at each home.",
    ),
    (
        "Air pollution",
        "See how much polluted air reduces satisfaction at each home.",
    ),
];

const GENERATED_POLLUTION: Entries = &[
    (
        "Noise",
        "Street shading estimates recent traffic noise. Tap a home for measured passes and nearby businesses. Route trucks around homes while keeping buyers supplied.",
    ),
    (
        "Air pollution",
        "Nearby sources add together. Industrial sites emit less when idle. Tap a home to find its largest source and leave more space when building.",
    ),
];

const HAPPINESS: (&str, &str) = (
    "Happiness",
    "Compare resident happiness across homes. Tap a building for its satisfaction based on needs. Scores are provisional while trip data is missing.",
);

fn fares(generated: bool) -> HelpEntry {
    let (ride, trips, shoppers) = if generated {
        (
            "commute",
            "commutes",
            " Shoppers can ride to a shop and home, with one change each way. They pay fares and earn no funding.",
        )
    } else {
        ("ride", "trips", "")
    };
    HelpEntry {
        name: "Fleet and fares".into(),
        detail: format!(
            "Each bus costs $800 to buy and $60 per full day in service. Riders pay $3 once, including a transfer. The town earns $3 in funding for a completed {ride} and $6 more if it reaches the last stop within twice the empty-road drive plus one hour. Five to ten direct {trips} cover a bus for a day.{shoppers} Move an empty bus to another line, or pause a line to make all its buses available. If money runs out, resume the line in Transport when you can afford it. Open Town accounts to check spending."
        ),
    }
}

/// Every topic, for the rules that this town follows.
fn topics(generated: bool) -> Vec<HelpTopic> {
    let entry = |&(name, detail): &(&str, &str)| HelpEntry {
        name: name.into(),
        detail: detail.into(),
    };
    let topic = |title: &str, parts: &[&[(&str, &str)]]| HelpTopic {
        title: title.into(),
        entries: parts.iter().copied().flatten().map(entry).collect(),
    };
    let (preview, production, pollution) = if generated {
        (GENERATED_PREVIEW, PRODUCTION, GENERATED_POLLUTION)
    } else {
        (PREVIEW, &[][..], POLLUTION)
    };
    let mut tools = topic("Tools", &[TOOLS, &[preview], TOWN, production, &[MONEY]]);
    tools.entries.push(fares(generated));
    tools.entries.extend(EDITS.iter().map(entry));
    vec![
        tools,
        topic("Map and gestures", &[MAP]),
        topic("Drawing roads", &[DRAWING]),
        topic("Advanced roads", &[ADVANCED]),
        topic("Junctions", &[JUNCTIONS]),
        topic("Map layers", &[LAYERS, pollution, &[HAPPINESS]]),
    ]
}

#[uniffi::export]
impl Game {
    /// The entries that hold every word of `query`, or all of them for an
    /// empty one. A topic with no entry left is not there.
    pub fn help(&self, query: String) -> Vec<HelpTopic> {
        let query = query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let mut all = topics(self.0.lock().unwrap().sim.generated_play());
        for topic in &mut all {
            let title = topic.title.to_lowercase();
            topic.entries.retain(|entry| {
                let text = format!("{title} {} {}", entry.name, entry.detail).to_lowercase();
                words.iter().all(|word| text.contains(word))
            });
        }
        all.retain(|topic| !topic.entries.is_empty());
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(topics: &[HelpTopic]) -> Vec<&str> {
        let entries = topics.iter().flat_map(|topic| &topic.entries);
        entries.map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn a_search_keeps_entries_with_every_word() {
        let game = Game::generated(7);
        let all = game.help("  ".into());
        assert_eq!(all.len(), 6);
        assert_eq!(names(&game.help("PRIORITY end".into())), ["Priority road"]);
        // The title of a topic counts for each of its entries.
        assert_eq!(game.help("advanced".into()), all[3..4]);
        assert!(game.help("carburettor".into()).is_empty());
    }

    #[test]
    fn a_numbered_town_explains_its_own_rules() {
        let numbered = Game::generated(7).help(String::new());
        let classic = crate::classic_town(None).unwrap().help(String::new());
        for name in ["Production", "Shop capacity"] {
            assert!(names(&numbered).contains(&name) && !names(&classic).contains(&name));
        }
        let said = |topics: &[HelpTopic]| {
            let entries = topics.iter().flat_map(|topic| &topic.entries);
            let mut fares = entries.filter(|entry| entry.name == "Fleet and fares");
            fares.next().unwrap().detail.clone()
        };
        assert!(said(&numbered).contains("completed commute"));
        assert!(said(&classic).contains("completed ride") && !said(&classic).contains("Shoppers"));
    }

    /// The figures come from the rules, so a change there must reach the text.
    #[test]
    fn the_figures_are_those_of_the_game() {
        let game = Game::generated(7);
        let f: serde_json::Value = serde_json::from_str(&game.bus_finances()).unwrap();
        let said = fares(true).detail;
        let bus = format!("${} to buy and ${} per full day", f["price"], f["daily"]);
        assert!(said.contains(&bus), "{bus}");
        assert!(said.contains(&format!("pay ${} once", f["fare"])));
        let base = f["baseFunding"].as_u64().unwrap();
        let most = f["funding"].as_u64().unwrap();
        assert!(said.contains(&format!("earns ${base} in funding")));
        assert!(said.contains(&format!("${} more", most - base)));
    }

    #[test]
    fn nothing_speaks_of_a_mouse_or_a_keyboard() {
        for generated in [false, true] {
            for topic in topics(generated) {
                for entry in topic.entries {
                    let text = format!("{} {}", entry.name, entry.detail).to_lowercase();
                    for word in ["click", "mouse", "press", "hover", " key ", "scroll"] {
                        assert!(!text.contains(word), "{word} in {}", entry.name);
                    }
                }
            }
        }
    }
}
