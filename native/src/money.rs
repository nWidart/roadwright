//! Read the finance reports that the web game reads, and explain them in the
//! same words. See `app/src/transit/finance.ts` and `progress/finances.ts`.
use crate::Game;
use crate::words::{dollars, signed};
use serde::Deserialize;
use sim::budget;
use sim_wasm::Sim;

/// The money of one day, as in `Sim::bus_finances`.
#[derive(Clone, Copy, Deserialize)]
pub(crate) struct Ledger {
    fares: f64,
    funding: f64,
    costs: f64,
    pub deliveries: f64,
}

impl Ledger {
    /// What the buses earned less what they cost.
    pub fn buses(&self) -> f64 {
        self.fares + self.funding - self.costs
    }

    pub fn had_buses(&self) -> bool {
        self.fares > 0. || self.funding > 0. || self.costs > 0.
    }
}

#[derive(Deserialize)]
pub(crate) struct Night {
    pub maintenance: f64,
    pub relief: f64,
}

/// `Sim::bus_finances`, which the web reads for the budget and for buses.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Finances {
    pub cash: f64,
    pub free: bool,
    pub price: f64,
    pub daily: f64,
    pub fare: f64,
    pub funding: f64,
    pub base_funding: f64,
    pub owned: u32,
    pub available: u32,
    pub unfunded: u32,
    pub last: Option<Ledger>,
    pub midnight: Option<Night>,
}

impl Finances {
    pub fn read(sim: &Sim) -> Self {
        serde_json::from_str(&sim.bus_finances()).expect("the finances of this build")
    }
}

#[derive(Deserialize)]
struct Assessment {
    maintenance: f64,
}

#[derive(Deserialize)]
struct Statement {
    day: u32,
    free: bool,
    workers: f64,
    relief: f64,
    activity: Ledger,
    assessment: Assessment,
}

#[derive(Deserialize)]
struct Forecast {
    samples: u32,
    operating: f64,
}

#[derive(Deserialize)]
struct Accounts {
    days: Vec<Statement>,
    cash: f64,
    forecast: Forecast,
}

/// What to say beside one day of the `accounts` report. A text is empty when
/// the web shows none.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct DayNotes {
    pub day: u32,
    /// "Day 4", with " · From dawn" or " · Free build at midnight".
    pub title: String,
    /// Under "On-time workers", for the last day only.
    pub attendance: String,
    /// Under "Operating result": what changed since the day before.
    pub comparison: String,
    /// Above the day: why the balance is low.
    pub warning: String,
}

/// The words that go with the numbers of `accounts`.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct FinanceNotes {
    /// "Cash in 7 days", or "7-day shortfall" below zero.
    pub week_title: String,
    pub week: f64,
    /// The warning while no day has ended yet.
    pub warning: String,
    pub days: Vec<DayNotes>,
    /// Under the forecast.
    pub forecast: String,
    /// The paragraphs under "What changes the balance?".
    pub rules: Vec<String>,
}

fn warning(forecast: f64, relief: f64) -> String {
    let relieved = format!(
        "Upkeep is reduced if needed to leave {} for repairs.",
        dollars(budget::FLOOR.into())
    );
    if forecast < 0. {
        format!(
            "Running costs exceed expected income. Review quiet bus periods and wide roads. {relieved}"
        )
    } else if relief > 0. {
        relieved
    } else {
        String::new()
    }
}

/// The first day starts at dawn, so it does not compare with a full day.
fn comparison(day: &Statement, previous: Option<&Statement>) -> String {
    let Some(old) =
        previous.filter(|old| !old.free && !day.free && old.day != 1 && old.day + 1 == day.day)
    else {
        return String::new();
    };
    format!(
        "Since Day {}, shift income changed by {}, road upkeep by {} and bus service costs by {}.",
        old.day,
        signed(day.workers - old.workers),
        signed(day.assessment.maintenance - old.assessment.maintenance),
        signed(day.activity.costs - old.activity.costs)
    )
}

fn notes(accounts: &Accounts, generated: bool, missed: Option<u32>) -> FinanceNotes {
    let forecast = &accounts.forecast;
    let week = accounts.cash + 7. * forecast.operating;
    let days = accounts.days.iter().enumerate().map(|(i, day)| {
        let latest = i + 1 == accounts.days.len();
        DayNotes {
            day: day.day,
            title: format!(
                "Day {}{}",
                day.day,
                if day.free {
                    " · Free build at midnight"
                } else if day.day == 1 {
                    " · From dawn"
                } else {
                    ""
                }
            ),
            attendance: match missed.filter(|_| latest) {
                Some(0) => "All available shift income earned.".into(),
                Some(more) => format!("{} more for perfect attendance.", dollars(more.into())),
                None => String::new(),
            },
            comparison: if generated {
                comparison(day, i.checked_sub(1).map(|i| &accounts.days[i]))
            } else {
                String::new()
            },
            warning: warning(forecast.operating, day.relief),
        }
    });
    let mut rules = Vec::new();
    if generated {
        rules.push(format!(
            "The first {} on-time workers earn {} each, then {} each. Compare extra shift income with daily upkeep and bus costs.",
            budget::FULL_RATE_WORKERS,
            dollars(budget::FOR_EACH_ON_TIME.into()),
            dollars(budget::FOR_EACH_EXTRA.into())
        ));
    }
    rules.extend(
        [
            "Every four residents pay $1. Each filled shop job pays $1 when all its products have arrived recently.",
            "Upkeep follows construction value. The first $500 is free, the next $30,000 costs 2% daily, then 1% on the rest.",
            "A bus costs $60 per full day. Timely trips earn $6 extra. Reduce service during quiet hours to save money.",
        ]
        .map(String::from),
    );
    FinanceNotes {
        week_title: if week < 0. {
            "7-day shortfall"
        } else {
            "Cash in 7 days"
        }
        .into(),
        week,
        warning: warning(forecast.operating, 0.),
        days: days.collect(),
        forecast: format!(
            "{} Based on current taxes, roads and schedules. Excludes rewards, purchases and relief.",
            match forecast.samples {
                0 => "Variable income starts after a full day.".into(),
                1 => "Variable income uses 1 recent day.".into(),
                n => format!("Variable income uses {n} recent days."),
            }
        ),
        rules,
    }
}

/// How the town earns money, for the overview. Empty with free build on.
pub(crate) fn pay_rules(sim: &Sim) -> String {
    if sim.free_build() {
        return String::new();
    }
    format!(
        "{} daily + {} for each of the first {} workers on time, then {} each. {} on delivery · {} loads to current buildings.",
        dollars(budget::FLOOR.into()),
        dollars(budget::FOR_EACH_ON_TIME.into()),
        budget::FULL_RATE_WORKERS,
        dollars(budget::FOR_EACH_EXTRA.into()),
        dollars(budget::FOR_EACH_LOAD.into()),
        sim.delivery_count()
    )
}

#[uniffi::export]
impl Game {
    /// Ask for this together with `accounts`, from the same moment.
    pub fn finance_notes(&self) -> FinanceNotes {
        let sim = &self.0.lock().unwrap().sim;
        let accounts = serde_json::from_str(&sim.city_finances()).expect("accounts of this build");
        notes(&accounts, sim.generated_play(), sim.missed_pay())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: u32, workers: f64, upkeep: f64, costs: f64) -> Statement {
        Statement {
            day,
            free: false,
            workers,
            relief: 0.,
            activity: Ledger {
                fares: 0.,
                funding: 0.,
                costs,
                deliveries: 0.,
            },
            assessment: Assessment {
                maintenance: upkeep,
            },
        }
    }

    fn accounts(days: Vec<Statement>, cash: f64, operating: f64) -> Accounts {
        Accounts {
            days,
            cash,
            forecast: Forecast {
                samples: 1,
                operating,
            },
        }
    }

    #[test]
    fn a_day_compares_only_with_the_full_paid_day_before_it() {
        let mut report = accounts(
            vec![
                day(1, 40., 5., 0.),
                day(2, 80., 5., 60.),
                day(3, 100., 12., 0.),
                day(5, 100., 12., 0.),
            ],
            100.,
            -20.,
        );
        let said = notes(&report, true, Some(1200));
        let comparisons: Vec<_> = said.days.iter().map(|d| d.comparison.as_str()).collect();
        assert_eq!(
            comparisons,
            [
                "",
                "",
                "Since Day 2, shift income changed by +$20, road upkeep by +$7 and bus service costs by −$60.",
                ""
            ]
        );
        assert_eq!(said.days[0].title, "Day 1 · From dawn");
        assert_eq!(said.days[2].attendance, "");
        assert_eq!(
            said.days[3].attendance,
            "$1,200 more for perfect attendance."
        );
        assert_eq!(
            (said.week_title.as_str(), said.week),
            ("7-day shortfall", -40.)
        );
        assert!(said.warning.starts_with("Running costs exceed"));
        assert!(said.warning.ends_with("leave $80 for repairs."));
        assert_eq!(
            said.rules[0],
            "The first 50 on-time workers earn $4 each, then $1 each. Compare extra shift income with daily upkeep and bus costs."
        );
        assert!(
            said.forecast
                .starts_with("Variable income uses 1 recent day. Based on")
        );

        // The older rules have none of the shift income texts.
        report.forecast.operating = 20.;
        report.days[1].relief = 3.;
        report.days[1].free = true;
        let said = notes(&report, false, None);
        assert_eq!(said.rules.len(), 3);
        assert!(said.warning.is_empty() && said.days[0].warning.is_empty());
        assert_eq!(
            said.days[1].warning,
            "Upkeep is reduced if needed to leave $80 for repairs."
        );
        assert_eq!(said.days[1].title, "Day 2 · Free build at midnight");
        assert!(said.days.iter().all(|d| d.comparison.is_empty()));
    }

    #[test]
    fn the_notes_follow_the_accounts_of_a_played_town() {
        let game = Game::generated(0);
        crate::generated_tests::settle(&game);
        assert!(game.finance_notes().days.is_empty());
        game.advance(4100);
        let said = game.finance_notes();
        assert_eq!(said.days[0].day, 1);
        assert_ne!(said.days[0].attendance, "");
        let sim = &game.0.lock().unwrap().sim;
        assert_eq!(
            pay_rules(sim),
            format!(
                "$80 daily + $4 for each of the first 50 workers on time, then $1 each. $3 on delivery · {} loads to current buildings.",
                sim.delivery_count()
            )
        );
    }
}
