//! A plot under the pointer, without picking it or building a full panel.
use crate::Sim;
use glam::Vec2;
use hecs::Entity;
use sim::town::{
    Building, Delivery, Kind, MET, Need, NeedState, PenaltyKind, Person, Why, plot_effects,
    satisfaction,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    /// A tooltip and its plot in map coordinates, or empty away from buildings.
    pub fn building_hover(&self, x: f32, y: f32, overlay: &str) -> String {
        let Some(id) = self.town.building_at(Vec2::new(x, y)) else {
            return String::new();
        };
        let b = self.town.entities().get::<&Building>(id).unwrap();
        let spec = b.model.spec();
        let needs = self.town.needs(&self.world, id);
        let role = if b.kind == Kind::Residential {
            "residents"
        } else {
            "workers"
        };
        let mut detail = format!(
            "{}/{} {role} · {} here now",
            b.taken,
            b.places,
            self.town.visitors(id)
        );
        let area = self.town.area_name(b.pos);
        if !area.is_empty() {
            detail.push_str(&format!(" · {area}"));
        }
        if let Some(output) = spec.output {
            detail.push_str(&format!(" · Makes {}", output.name()));
        } else if b.has_trip && !needs.iter().any(|need| need.state() == NeedState::Pending) {
            detail.push_str(&format!(
                " · {:.0}% satisfied",
                (100. * satisfaction(&needs)).round()
            ));
        }
        let (status, tone) = match overlay {
            "access" => match plot_effects(&needs)[0] {
                n if n < 0. => ("Route unknown".into(), "neutral"),
                0. => ("Has route".into(), "good"),
                _ => ("Route blocked".into(), "bad"),
            },
            "noise" => penalty("noise", plot_effects(&needs)[1]),
            "air" => penalty("air pollution", plot_effects(&needs)[2]),
            "mood" if b.kind == Kind::Residential => self.home_mood(id),
            "logistics" => freight(&needs),
            _ => verdict(&needs, b.has_trip),
        };
        serde_json::json!({
            "kind": "building",
            "title": spec.name,
            "detail": detail,
            "status": status,
            "tone": tone,
            "line": b.corners().map(|p| p.to_array()).as_flattened(),
            "width": 0
        })
        .to_string()
    }

    fn home_mood(&self, id: Entity) -> (String, &'static str) {
        let mut sum = 0.;
        let mut count = 0;
        for person in self
            .town
            .entities()
            .query::<&Person>()
            .iter()
            .filter(|p| p.home == id)
        {
            sum += self.town.mood(person, &self.world);
            count += 1;
        }
        if count == 0 {
            return ("No residents".into(), "neutral");
        }
        let mood = sum / count as f32;
        let tone = if mood < 0.4 {
            "bad"
        } else if mood < 0.7 {
            "warn"
        } else {
            "good"
        };
        (format!("Resident happiness {:.0}%", 100. * mood), tone)
    }
}

fn penalty(name: &str, cost: f32) -> (String, &'static str) {
    if cost < 0. {
        return (format!("No {name} reading"), "neutral");
    }
    if cost == 0. {
        return (format!("No {name} penalty"), "good");
    }
    (
        if cost < 0.01 {
            format!("{name} penalty <1%")
        } else {
            format!("−{:.0}% from {name}", 100. * cost)
        },
        if cost < 0.1 { "warn" } else { "bad" },
    )
}

fn freight(needs: &[Need]) -> (String, &'static str) {
    let Some(need) = needs
        .iter()
        .filter(|n| n.kind == PenaltyKind::SupplyDelivery)
        .max_by(|a, b| a.cost.total_cmp(&b.cost))
    else {
        return ("No freight links".into(), "neutral");
    };
    let product = need.product.map(|r| r.name());
    let Why::Freight { out, delivery } = need.why else {
        return match product {
            Some(name) if need.why == Why::NoSupplier => (format!("{name} · no supplier"), "bad"),
            Some(name) => (format!("{name} · route blocked"), "bad"),
            None => ("Freight route blocked".into(), "bad"),
        };
    };
    let direction = product.unwrap_or(if out { "Outbound" } else { "Inbound" });
    let (state, tone) = match delivery {
        Delivery::Stocked if out => ("buyers full", "good"),
        Delivery::Stocked => ("in stock", "good"),
        Delivery::Incoming => ("on the way", "neutral"),
        Delivery::None => ("awaiting first delivery", "neutral"),
        Delivery::Stale(_) => ("overdue", "bad"),
        Delivery::Recent { slowness, .. } if 1. / slowness < 0.3 => ("poor", "bad"),
        Delivery::Recent { slowness, .. } if 1. / slowness < 0.7 => ("delayed", "warn"),
        Delivery::Recent { .. } => ("flowing", "good"),
    };
    (format!("{direction} · {state}"), tone)
}

fn verdict(needs: &[Need], has_trip: bool) -> (String, &'static str) {
    // Keep the panel's first need on a tie.
    let worst = needs
        .iter()
        .rev()
        .filter(|n| n.cost >= MET)
        .max_by(|a, b| a.cost.total_cmp(&b.cost));
    let Some(need) = worst else {
        return if !has_trip || needs.iter().any(|n| n.state() == NeedState::Pending) {
            ("Waiting for trips".into(), "neutral")
        } else {
            ("All needs met".into(), "good")
        };
    };
    let problem = match need.why {
        Why::NoRoad => "No road access",
        Why::Blocked(..) => match need.kind {
            PenaltyKind::SupplyDelivery => "Freight route blocked",
            PenaltyKind::NearbyCommercial => "Shop route blocked",
            _ => "Commute blocked",
        },
        Why::NoSupplier => "Missing supplier",
        Why::Freight {
            delivery: Delivery::Incoming,
            ..
        } => "Delivery on the way",
        Why::TooFar => "Shops too far away",
        Why::Staff { filled, .. } if filled < 1. => "Needs workers",
        Why::Staff { .. } | Why::Drives(_) => "Slow commute",
        Why::Reaches(_) => "Limited town access",
        Why::Freight {
            delivery: Delivery::None,
            ..
        } => "No deliveries yet",
        Why::Freight { .. } => "Late deliveries",
        _ => need.kind.label(),
    };
    (
        problem.into(),
        if need.state() == NeedState::Unmet {
            "bad"
        } else {
            "warn"
        },
    )
}

#[cfg(test)]
mod tests {
    use crate::{Sim, tests::hamlet_sim};
    use serde_json::Value;

    fn hover(sim: &Sim, x: f32, y: f32, overlay: &str) -> Value {
        serde_json::from_str(&sim.building_hover(x, y, overlay)).unwrap()
    }

    #[test]
    fn hovering_keeps_selection_and_outlines_the_plot() {
        let mut sim = Sim::scenario("river").unwrap();
        assert!(sim.pick_building(385., 345.));
        let before = sim.inspect_building();
        assert_eq!(sim.building_hover(-500., -500., ""), "");
        let home = hover(&sim, 115., 305., "");
        assert_eq!(home["kind"], "building");
        assert_eq!(home["width"], 0);
        let line: Vec<f32> = serde_json::from_value(home["line"].clone()).unwrap();
        assert_eq!(line.len(), 8);
        let plot = sim.building_at(115., 305.);
        for corner in line.as_chunks::<2>().0 {
            assert_eq!((corner[0] - plot[0]).abs(), plot[4] / 2.);
            assert_eq!((corner[1] - plot[1]).abs(), plot[3] / 2.);
        }
        assert!(home["detail"].as_str().unwrap().contains("residents"));
        assert_eq!(home["tone"], "bad");
        assert_eq!(hover(&sim, 115., 305., "access")["status"], "Route blocked");
        assert_eq!(sim.inspect_building(), before);
    }

    #[test]
    fn no_trips_is_not_a_measured_success() {
        let mut sim = hamlet_sim();
        let p = sim.build_preview(120., 520., 0);
        assert!(sim.build_place(120., 520., 0));
        let tip = |layer| hover(&sim, p[0], p[1], layer);
        assert_eq!(tip("")["tone"], "neutral");
        assert!(
            !tip("")["detail"]
                .as_str()
                .unwrap()
                .contains("100% satisfied")
        );
        assert_eq!(tip("")["status"], "Waiting for trips");
        assert_eq!(tip("access")["status"], "Route unknown");
        assert_eq!(tip("noise")["status"], "No noise penalty");
        assert_eq!(tip("air")["status"], "No air pollution penalty");
        assert_eq!(tip("mood")["status"], "No residents");
        for _ in 0..600 {
            sim.step();
        }
        let mood = sim.building_moods()[0];
        assert!(mood >= 0.);
        assert_eq!(
            hover(&sim, p[0], p[1], "mood")["status"],
            format!("Resident happiness {:.0}%", mood * 100.)
        );
    }

    #[test]
    fn a_completed_visit_does_not_measure_a_commute() {
        use super::*;
        let mut commute = Need {
            product: None,
            kind: PenaltyKind::WorkplaceAccess,
            cost: 0.,
            why: Why::Drives(None),
        };
        assert_eq!(verdict(&[commute], true).1, "neutral");
        commute.why = Why::Drives(Some(1.));
        assert_eq!(verdict(&[commute], true).1, "good");
    }

    #[test]
    fn freight_shows_the_product_and_blocked_delivery() {
        let sim = Sim::scenario("freight").unwrap();
        let farm = hover(&sim, 550., 345., "logistics");
        assert_eq!(farm["title"], "Farm");
        let detail = farm["detail"].as_str().unwrap();
        assert!(detail.contains("workers") && detail.contains("Grain") && !detail.contains('%'));
        assert_eq!(farm["status"], "Freight route blocked");
        assert_eq!(farm["tone"], "bad");
        assert_eq!(hover(&sim, 550., 345., "noise")["tone"], "neutral");
    }
}
