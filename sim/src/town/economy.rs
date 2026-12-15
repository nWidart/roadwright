//! Collect taxes and upkeep at midnight. Reuse the mission supply rule.
use super::*;
use crate::budget::{self, Assessment, Statement};
use serde_json::{Value, json};

impl Town {
    pub(super) fn assess(&self, world: &World) -> Assessment {
        if world.budget().is_free() {
            return Assessment::default();
        }
        let mut residents = 0;
        let mut commercial = 0;
        for (id, b) in self.entities.query::<(Entity, &Building)>().iter() {
            match b.kind {
                Kind::Residential => residents += b.taken,
                Kind::Commercial if self.shop_supplied(id, b, world.tick()) => {
                    commercial += b.taken
                }
                _ => {}
            }
        }
        Assessment {
            residential: residents / 4,
            commercial,
            maintenance: budget::upkeep(budget::network_value(world.graph())),
        }
    }

    /// Build this report only when the player opens the finance window.
    /// Use the network as it stands, and recent days for variable earnings.
    pub fn city_finances(&self, world: &World) -> Value {
        let budget = world.budget();
        let days = budget.accounts.days.iter().flatten().collect::<Vec<_>>();
        let history: Vec<_> = days
            .iter()
            .map(|d| {
                let mut item = json!(d);
                item["operating"] = json!(d.operating());
                item["net"] = json!(d.net());
                item
            })
            .collect();
        let recent: Vec<_> = days.into_iter().filter(|d| !d.free && d.day != 1).collect();
        let average = |get: fn(&Statement) -> u32| {
            let total: u64 = recent.iter().map(|d| u64::from(get(d))).sum();
            (total as f64 / recent.len().max(1) as f64).round() as i64
        };
        let service = self.daily_service_cost();
        let transit = if service > 0. {
            average(|d| d.activity.fares) + average(|d| d.activity.funding)
        } else {
            0
        };
        let assessment = self.assess(world);
        let workers = average(|d| d.workers);
        let toll = average(|d| d.toll);
        let deliveries = average(|d| d.activity.deliveries);
        let income = i64::from(budget::FLOOR + assessment.residential + assessment.commercial)
            + workers
            + toll
            + deliveries
            + transit;
        // A ledger only includes transactions posted during the day.
        let change = |activity| {
            Statement {
                activity,
                ..Default::default()
            }
            .net()
        };
        let today = budget.accounts.today;
        // Older towns can have a payment without an itemised statement.
        let previous = budget.last_day().filter(|_| history.is_empty()).map(|day| {
            let activity = budget.accounts.last;
            let net = activity.map(|a| change(a) + i64::from(day.earned));
            json!({"day": day.day, "earned": day.earned, "activity": activity, "net": net})
        });
        json!({
            "days": history, "cash": budget.money(), "today": today,
            "todayNet": change(today), "previous": previous, "free": budget.is_free(),
            "unfunded": self.unfunded_lines(),
            "forecast": {
                "samples": recent.len(), "assessment": assessment, "service": service,
                "base": budget::FLOOR, "workers": workers, "toll": toll, "deliveries": deliveries,
                "transit": transit,
                "operating": income as f64 - assessment.maintenance as f64 - service
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{FLOOR, START};
    use crate::save::{load, save};
    use crate::town::logistics::{DeliveryHealth, Order};
    use crate::town::tests::{put, street};

    #[test]
    fn only_occupied_homes_and_staffed_supplied_shops_pay_tax() {
        let mut world = World::new(street());
        world.budget_mut().set_free(false);
        let mut town = Town::new();
        let home = put(&mut town, world.graph(), 40., 12., Model::SmallResidential);
        let shop = put(
            &mut town,
            world.graph(),
            150.,
            -14.,
            Model::MediumCommercial,
        );
        let empty = town.assess(&world);
        assert_eq!((empty.residential, empty.commercial), (0, 0));
        town.entities.get::<&mut Building>(home).unwrap().taken = 8;
        town.entities.get::<&mut Building>(shop).unwrap().taken = 4;
        let orders: Vec<_> = Order::at(shop, Model::MediumCommercial).collect();
        assert!(orders.len() > 1);
        for order in orders {
            assert_eq!(town.assess(&world).commercial, 0);
            town.freight
                .inbound
                .insert(order, DeliveryHealth::default());
        }
        let full = town.assess(&world);
        assert_eq!((full.residential, full.commercial), (2, 4));
        let stale = ticks(super::super::logistics::delivery_fresh()) + 1;
        assert!(!town.shop_supplied(shop, &town.building(shop).unwrap(), stale));
        town.entities.get::<&mut Building>(shop).unwrap().taken = 0;
        assert_eq!(town.assess(&world).commercial, 0);
    }

    #[test]
    fn daily_statement_matches_the_treasury_and_keeps_seven_days_across_loads() {
        let mut world = World::new(street());
        let mut town = Town::new();
        world.budget_mut().set_free(false);
        world.budget_mut().award_level(200);
        world.budget_mut().pay_deliveries(2);
        for _ in 0..ticks(DAY) {
            town.step(&mut world);
        }
        let report = town.city_finances(&world);
        assert_eq!(report["days"][0]["net"], world.budget().money() - START);
        assert_eq!(
            report["days"][0]["operating"],
            world.budget().money() - START - 200
        );
        let (mut world, mut town) = load(&save(&world, &town)).unwrap();
        assert_eq!(report, town.city_finances(&world));
        for _ in 0..ticks(7. * DAY) {
            town.step(&mut world);
        }
        let report = town.city_finances(&world);
        assert_eq!(report["days"].as_array().unwrap().len(), 7);
        assert_eq!(report["days"][0]["day"], 2);
        assert_eq!(report["days"][6]["day"], 8);
        assert_eq!(report["forecast"]["operating"], FLOOR as f64);
    }

    #[test]
    fn current_activity_is_separate_from_midnight_and_legacy_results() {
        let mut world = World::new(street());
        let town = Town::new();
        assert_eq!(town.city_finances(&world)["free"], true);
        let budget = world.budget_mut();
        budget.set_free(false);
        budget.award_level(100);
        budget.pay(30).unwrap();
        let report = town.city_finances(&world);
        assert_eq!(report["free"], false);
        assert_eq!(report["todayNet"], 70);
        assert!(report["previous"].is_null());
        world.budget_mut().end_day(1, 0, 0, Default::default());
        let report = town.city_finances(&world);
        assert_eq!(report["todayNet"], 0);
        assert_eq!(report["days"][0]["net"], FLOOR + 70);
        assert!(report["previous"].is_null());

        // Older saves can have yesterday's activity but no itemised statements.
        world.budget_mut().accounts.days = Default::default();
        let previous = &town.city_finances(&world)["previous"];
        assert_eq!(previous["day"], 1);
        assert_eq!(previous["earned"], FLOOR);
        assert_eq!(previous["activity"]["roads"], 30);
        assert_eq!(previous["net"], FLOOR + 70);
        world.budget_mut().accounts.last = None;
        let previous = &town.city_finances(&world)["previous"];
        assert!(previous["activity"].is_null() && previous["net"].is_null());
    }

    #[test]
    fn a_reduced_bus_schedule_changes_the_forecast_before_midnight() {
        let mut world = World::new(street());
        let mut town = Town::new();
        world.budget_mut().set_free(false);
        let points = vec![Vec2::new(40., 0.), Vec2::new(250., 0.)];
        town.set_service(
            &mut world,
            0,
            points,
            vec![[6, 3], [10, 1], [16, 3], [20, 0]],
            5,
        )
        .unwrap();
        assert_eq!(town.city_finances(&world)["forecast"]["service"], 75.);
        town.pause_line(&mut world, 1, true);
        assert_eq!(town.city_finances(&world)["forecast"]["service"], 0.);
    }
}
