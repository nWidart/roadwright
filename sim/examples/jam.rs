//! Loads a town that a player kept, runs it, and says who stands still at
//! the end of their lane and what they wait for: to find out why traffic
//! locks up.
//!
//! cargo run --release --example jam -- path/to/town.json [seconds]
//!
//! The town is what the page keeps in local storage as `roadwright.town`.
//! A player can download it from the console of their browser:
//!
//! ```js
//! const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([localStorage.getItem('roadwright.town')])); a.download = 'town.json'; a.click();
//! ```
//!
//! It runs for 120 s unless told otherwise, then lists the junctions with the
//! most vehicles standing still in the lanes into them. Set `NODE` to a node number to
//! list each lane into that junction, where it may go, and who is on it.
//! Set `WATCH` to lane numbers, such as `518,519`, to count each minute how
//! many vehicles came off those lanes.

use std::collections::{HashMap, HashSet};

use hecs::Entity;

use sim::graph::{EdgeId, NodeId};
use sim::save;
use sim::vehicle::{GiveWay, Motion, Route, Trip};
use sim::world::DT;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("the town, as the page keeps it");
    let seconds: f32 = args.next().map_or(120.0, |s| s.parse().unwrap());
    let kept = std::fs::read_to_string(path).unwrap();
    let (mut world, mut town) = save::load(&game_bytes(&kept)).unwrap();
    let start = world.tick();
    let mut arrivals = 0;
    let mut emergencies = 0;
    let mut peak_braking = 0_f32;
    let mut longest = 0_f32;
    let blocked = world.entries_without_room();
    // Every minute: how many stand still, and how many came off each lane
    // into the junction asked about.
    let watched: Vec<u32> = std::env::var("WATCH")
        .map(|w| w.split(',').map(|e| e.parse().unwrap()).collect())
        .unwrap_or_default();
    let on_watched = |world: &sim::world::World| -> HashSet<Entity> {
        world
            .entities()
            .query::<(Entity, &Route)>()
            .iter()
            .filter(|(_, r)| watched.contains(&r.edge().0))
            .map(|(id, _)| id)
            .collect()
    };
    let mut before = on_watched(&world);
    let mut left = 0;
    for step in 0..(seconds / DT) as u32 {
        town.step(&mut world);
        for trip in world.arrivals() {
            arrivals += 1;
            longest = longest.max(trip.travel_time);
        }
        // Count steps with hard braking as in the traffic samples.
        emergencies += usize::from(world.hardest_braking() > 6.5);
        peak_braking = peak_braking.max(world.hardest_braking());
        let now = on_watched(&world);
        left += before.difference(&now).count();
        before = now;
        if (step + 1) % 600 == 0 {
            let still = world
                .entities()
                .query::<&Motion>()
                .iter()
                .filter(|m| m.speed < 0.1)
                .count();
            println!(
                "minute {}: {} still of {}, {} came off lanes {:?}",
                (step + 1) / 600,
                still,
                world.vehicle_count(),
                left,
                watched
            );
            left = 0;
        }
    }
    let now = world.tick();
    println!("ran {} s, from tick {start} to {now}", seconds);
    println!(
        "{arrivals} arrivals, {emergencies} emergency ticks, {} entries without room, peak braking {peak_braking:.2} m/s²",
        world.entries_without_room() - blocked
    );
    let graph = world.graph();
    // Vehicles on each edge, by place.
    let mut on: HashMap<EdgeId, Vec<(f32, f32)>> = HashMap::new();
    let mut fronts = Vec::new();
    let mut still = 0;
    let mut total = 0;
    let mut oldest = 0_f32;
    // How many stand still in the lanes into each junction.
    let mut queued: HashMap<NodeId, usize> = HashMap::new();
    // How many are near a junction, and how many of those in a lane that
    // does not lead their way.
    let (mut near, mut wrong) = (0, 0);
    for (route, motion, give_way, trip) in world
        .entities()
        .query::<(&Route, &Motion, &GiveWay, &Trip)>()
        .iter()
    {
        total += 1;
        oldest = oldest.max((now - trip.spawn_tick) as f32 * DT);
        let edge = graph.edge(route.edge());
        if let Some(next) = route.next()
            && edge.lane_end() - motion.pos < 150.0
        {
            near += 1;
            wrong += graph.turn_into(route.edge(), next).is_none() as usize;
        }
        if motion.speed < 0.1 {
            still += 1;
            *queued.entry(edge.to).or_default() += 1;
        }
        on.entry(route.edge())
            .or_default()
            .push((motion.pos, motion.length()));
        if motion.speed < 0.1 && edge.lane_end() - motion.pos < 3.0 {
            fronts.push((route.edge(), route.next(), *motion, *give_way));
        }
    }
    println!("longest trip {longest:.1}s, oldest unfinished {oldest:.1}s");
    println!("{still} of {total} vehicles stand still");
    println!(
        "{wrong} of {near} within 150 m of a junction are in a lane that does not lead their way"
    );
    let mut queued: Vec<_> = queued.into_iter().collect();
    queued.sort_by_key(|&(node, count)| (std::cmp::Reverse(count), node));
    for (node, count) in queued.into_iter().take(5) {
        let pos = graph.node(node).pos;
        println!("  n{} ({:.0}, {:.0}): {count} still", node.0, pos.x, pos.y);
    }
    // Every lane in at the node asked about, with where it may go, and the
    // vehicles on it from the front.
    if let Some(node) = std::env::var("NODE")
        .ok()
        .and_then(|n| n.parse::<u32>().ok())
    {
        let node = NodeId(node);
        println!(
            "n{} set by hand: {:?}",
            node.0,
            graph.connections_set(node).map(|links| links.len())
        );
        for &entry in graph.in_edges(node) {
            let edge = graph.edge(entry);
            let exits: Vec<String> = graph
                .turns(entry)
                .iter()
                .map(|t| {
                    format!(
                        "e{} (seg {} lane {})",
                        t.exit.0,
                        graph.edge(t.exit).segment.0,
                        graph.edge(t.exit).lane
                    )
                })
                .collect();
            println!(
                "  in e{} seg {} lane {} len {:.0} -> {}",
                entry.0,
                edge.segment.0,
                edge.lane,
                edge.length,
                exits.join(", ")
            );
            let mut cars: Vec<_> = world
                .entities()
                .query::<(&Route, &Motion, &GiveWay)>()
                .iter()
                .filter(|(r, _, _)| r.edge() == entry)
                .map(|(r, m, g)| {
                    (
                        m.pos,
                        m.speed,
                        m.class,
                        r.next(),
                        g.hold.holds_back(),
                        g.stuck_since.map(|s| (now - s) as f32 * DT),
                    )
                })
                .collect();
            cars.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (pos, speed, class, next, holding, stuck) in cars.iter().take(6) {
                println!(
                    "     {:.1} m ({:.1} to end) {:.1} m/s {:?} next {:?} holding {} stuck {:?}",
                    pos,
                    edge.lane_end() - pos,
                    speed,
                    class,
                    next.map(|n| n.0),
                    holding,
                    stuck
                );
            }
        }
    }
    fronts.sort_by_key(|f| f.0.0);
    for (edge_id, next, motion, give_way) in fronts {
        let edge = graph.edge(edge_id);
        let node = graph.node(edge.to);
        let stuck = give_way.stuck_since.map(|s| (now - s) as f32 * DT);
        let waiting = give_way.waiting_since.map(|s| (now - s) as f32 * DT);
        let exit = next.map(|next| {
            let exit = graph.edge(next);
            let cars = on.get(&next).map_or(0, Vec::len);
            let room = on
                .get(&next)
                .and_then(|v| v.iter().map(|(pos, length)| pos - length).reduce(f32::min))
                .map_or(exit.length, |tail| tail - exit.lane_start());
            let turn = graph.turn(edge_id, next).is_some();
            format!(
                "-> e{} (seg {} lane {}, {} cars, {:.1} m free at start, len {:.0}, joined {turn}, ends at n{})",
                next.0, exit.segment.0, exit.lane, cars, room, exit.length, exit.to.0
            )
        });
        println!(
            "e{} seg {} lane {} at n{} ({:.0}, {:.0}) {:?} stuck {:?} waiting {:?} holding {} {}",
            edge_id.0,
            edge.segment.0,
            edge.lane,
            edge.to.0,
            node.pos.x,
            node.pos.y,
            motion.class,
            stuck.map(|s| s.round()),
            waiting.map(|s| s.round()),
            give_way.hold.holds_back(),
            exit.unwrap_or_else(|| "(trip ends)".into()),
        );
    }
}

/// The bytes of the game in the town that the page keeps: the base64 text
/// of its `game` field.
fn game_bytes(kept: &str) -> Vec<u8> {
    let start = kept.find("\"game\":\"").expect("a game in the town") + 8;
    let text = &kept[start..start + kept[start..].find('"').unwrap()];
    let value = |letter: u8| match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let letters: Vec<u8> = text.bytes().filter(|&b| b != b'=').map(value).collect();
    letters
        .chunks(4)
        .flat_map(|four| {
            let bits =
                four.iter().fold(0u32, |bits, &v| bits << 6 | v as u32) << (6 * (4 - four.len()));
            let bytes = [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
            bytes.into_iter().take(four.len() - 1)
        })
        .collect()
}
