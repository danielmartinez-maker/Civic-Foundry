//! What each sector has of workers, goods, equipment and money, and what came and went since the
//! firms last settled their accounts. Nothing here decides anything: firms, trucks and the ledger
//! tell what they did, and what sectors have must always match it.

use std::collections::BTreeMap;

use prism_domain::economy::Sector;
use prism_domain::js_math::is_safe_integer;
use prism_domain::sectors::{Limit, SavedSectors, SectorBook, SectorFlows, SectorStocks};

use crate::economy::firms::Firm;
use crate::economy::stocks::{GOODS, Output};

/// More than the last digits of a sum of goods can be wrong by, for each unit that moved.
const ROUNDING: f64 = 1e-6;

pub(crate) type Books = BTreeMap<Sector, SectorBook>;

/// Saved books that cannot be, or do not match the firms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InvalidBooks;

/// The books of all sectors that have firms, or had some lately.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectorBooks(SavedSectors);

impl SectorBooks {
    /// The books that a save has, or new ones with what firms have now.
    pub(crate) fn load<'a>(
        saved: Option<SavedSectors>,
        firms: impl Iterator<Item = &'a Firm>,
    ) -> Result<Self, InvalidBooks> {
        let Some(saved) = saved else {
            let mut books = Self::default();
            books.close(firms);
            books.0.last.clear();
            return Ok(books);
        };
        let books = Self(saved);
        let is_open = |it: &SectorBook| it.after == SectorStocks::default();
        let now = books.with(firms);
        let mut all = now.values().chain(books.0.last.values());
        let is_valid =
            books.0.open.values().all(is_open) && all.all(|it| is_possible(it) && adds_up(it));
        is_valid.then_some(books).ok_or(InvalidBooks)
    }

    /// `None` if there is nothing to count.
    pub(crate) fn saved(&self) -> Option<SavedSectors> {
        (*self != Self::default()).then(|| self.0.clone())
    }

    /// Where to count what comes and goes.
    pub(crate) fn of(&mut self, sector: Sector) -> &mut SectorFlows {
        &mut self.0.open.entry(sector).or_default().flows
    }

    /// What has already been spent in this sector's open period. A posting
    /// must fit the save's exact whole-cent range.
    pub(crate) fn spent(&self, sector: Sector) -> i64 {
        self.0.open.get(&sector).map_or(0, |book| book.flows.spent)
    }

    /// Ends a time and starts the next one, with what firms have now.
    pub(crate) fn close<'a>(&mut self, firms: impl Iterator<Item = &'a Firm>) {
        self.0.last = self.with(firms);
        let still = self.0.last.iter().filter(|it| it.1.after.firms > 0);
        let next = still.map(|(&sector, book)| {
            let next = SectorBook {
                before: book.after,
                ..SectorBook::default()
            };
            (sector, next)
        });
        self.0.open = next.collect();
    }

    /// The books that are open, with what firms have now.
    pub(crate) fn with<'a>(&self, firms: impl Iterator<Item = &'a Firm>) -> Books {
        let mut books = self.0.open.clone();
        for firm in firms.filter(|it| it.is_open()) {
            let stocks = &mut books.entry(firm.sector()).or_default().after;
            stocks.firms += 1;
            stocks.jobs += u64::from(firm.job_capacity);
            stocks.workers += u64::from(firm.filled_jobs);
            for (sum, stock) in stocks.goods.iter_mut().zip(&firm.stocks.0) {
                *sum += stock.map_or(0.0, |it| it.on_hand);
            }
            if let Some(account) = &firm.account {
                stocks.equipment += account.equipment;
                stocks.cash += account.cash;
                stocks.debt += account.debt;
            }
        }
        books
    }

    /// The last time that is over, between two settlements.
    pub fn last(&self) -> &Books {
        &self.0.last
    }
}

/// Counts a shift of a firm, with the goods that it had before.
pub(crate) fn count_shift(flows: &mut SectorFlows, firm: &Firm, had: &[f64; GOODS], done: &Output) {
    for (at, (had, stock)) in had.iter().zip(&firm.stocks.0).enumerate() {
        let more = stock.map_or(0.0, |it| it.on_hand) - had;
        let to = if more > 0.0 {
            &mut flows.made
        } else {
            &mut flows.used
        };
        to[at] += more.abs();
    }
    let jobs = f64::from(firm.job_capacity);
    flows.possible += jobs;
    for &(limit, share) in done.limits.iter().filter(|it| it.1 > 0.0) {
        *flows.missed.entry(limit).or_default() += share * jobs;
    }
}

/// Whether what is there is what was there, with all that came and without all that went.
pub fn adds_up(book: &SectorBook) -> bool {
    let SectorBook {
        before,
        flows,
        after,
    } = book;
    let jobs = before.jobs + flows.jobs_opened == after.jobs + flows.jobs_closed;
    let goods = (0..GOODS).all(|at| {
        let came = before.goods[at] + flows.came[at] + flows.made[at];
        let went = flows.used[at] + flows.sent[at] + flows.lost[at];
        (came - went - after.goods[at]).abs() <= ROUNDING * (1.0 + came)
    });
    let equipment = before.equipment + flows.bought - flows.worn - flows.scrapped;
    let cash =
        before.cash + flows.earned + flows.borrowed - flows.spent - flows.repaid - flows.paid_out;
    let debt = before.debt + flows.borrowed - flows.repaid - flows.written_off;
    jobs && goods && [equipment, cash, debt] == [after.equipment, after.cash, after.debt]
}

/// Whether the numbers can be at all.
fn is_possible(book: &SectorBook) -> bool {
    let flows = &book.flows;
    let is_count = |it: u64| is_safe_integer(it as f64);
    let is_amount = |it: i64| it >= 0 && is_safe_integer(it as f64);
    let is_sum = |it: &f64| (0.0..=1e15).contains(it);
    let stocks = [&book.before, &book.after].into_iter().all(|it| {
        [it.firms, it.jobs, it.workers].into_iter().all(is_count)
            && it.workers <= it.jobs
            && it.goods.iter().all(is_sum)
            && [it.equipment, it.cash, it.debt].into_iter().all(is_amount)
    });
    let goods = [flows.came, flows.made, flows.used, flows.sent, flows.lost];
    let money = [
        flows.bought,
        flows.worn,
        flows.scrapped,
        flows.earned,
        flows.spent,
        flows.borrowed,
        flows.repaid,
        flows.written_off,
        flows.paid_out,
    ];
    stocks
        && is_count(flows.jobs_opened)
        && is_count(flows.jobs_closed)
        && goods.iter().flatten().all(is_sum)
        && money.into_iter().all(is_amount)
        && is_sum(&flows.possible)
        && flows.missed.values().all(is_sum)
}

/// The share of all work that was missed for each reason, the most first.
pub fn limits(flows: &SectorFlows) -> Vec<(Limit, f64)> {
    let missed = flows.missed.iter().filter(|it| *it.1 > 0.0);
    let mut limits: Vec<_> = missed
        .map(|(&limit, missed)| (limit, missed / flows.possible))
        .collect();
    limits.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    limits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use prism_domain::compat::city_save::ByZone;

    fn until(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, tick);
        city
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn sum(city: &City, of: impl Fn(&SectorBook) -> f64) -> f64 {
        city.economy().sectors().values().map(of).sum()
    }

    #[test]
    fn what_sectors_have_is_what_came_without_what_went() {
        let mut city = until(600);
        for tick in 601..1_300 {
            if tick == 900 {
                let mut firms = city.economy().firms();
                let cell = firms.find(|it| it.is_open()).unwrap().cell;
                drop(firms);
                city.clear(cell).unwrap();
            }
            city.step().unwrap();
            let economy = city.economy();
            for (sector, book) in economy.open_books().iter().chain(economy.sectors()) {
                assert!(adds_up(book), "{tick} {sector:?} {book:#?}");
            }
        }
        let last = city.economy().sectors();
        assert!(!last.is_empty() && last.values().all(adds_up));
        assert!(sum(&city, |it| it.flows.earned as f64) > 0.0);
        assert!(sum(&city, |it| it.flows.worn as f64) > 0.0);
        assert!(sum(&city, |it| it.flows.came.iter().sum()) > 0.0);
    }

    #[test]
    fn what_a_sector_missed_and_did_is_all_it_could_do() {
        let city = until(1_300);
        for book in city.economy().sectors().values() {
            let missed: f64 = limits(&book.flows).iter().map(|it| it.1).sum();
            assert!((0.0..=1.0 + 1e-9).contains(&missed), "{missed}");
        }
    }

    #[test]
    fn saved_books_must_match_the_firms() {
        let city = until(880);
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save["economyDomain"]["sectors"]);
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let same = load(&|_| ()).ok().unwrap();
        assert_eq!(same.economy().open_books(), city.economy().open_books());
        assert_eq!(same.economy().sectors(), city.economy().sectors());
        let first = |it: &serde_json::Value| {
            it["open"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .unwrap()
                .clone()
        };
        for (time, field, wrong) in [
            ("open", "worn", -1.0),
            ("open", "earned", 5.0),
            ("last", "bought", 1.5),
        ] {
            let is_refused = load(&|it| {
                let sector = first(it);
                it[time][sector]["flows"][field] = wrong.into();
            });
            assert!(is_refused.is_err(), "{time} {field}");
        }
        assert!(load(&|it| it["open"] = serde_json::json!({})).is_err());

        // Older saves have none, and count from now on.
        let mut older = load(&|it| *it = serde_json::Value::Null).ok().unwrap();
        assert!(older.economy().sectors().is_empty());
        run(&mut older, 1_100);
        for book in older.economy().sectors().values() {
            assert!(adds_up(book), "{book:?}");
        }
    }

    /// The shops of two futures of one city, just after firms settled.
    fn shops(tick: u64, change: impl Fn(&mut City)) -> [SectorBook; 2] {
        let mut usual = until(1_010);
        let mut other = usual.clone();
        change(&mut other);
        [&mut usual, &mut other].map(|city| {
            run(city, tick);
            city.economy().sectors()[&Sector::Retail].clone()
        })
    }

    #[test]
    fn higher_taxes_close_shops() {
        let rates = |rate| ByZone {
            residential: 0.09,
            commercial: rate,
            industrial: rate,
        };
        let [usual, taxed] = shops(1_260, |city| city.set_taxes(rates(0.25)).unwrap());
        let (few, many) = (usual.flows, taxed.flows);
        assert_eq!(few.earned, many.earned, "nobody buys less yet");
        assert!(few.jobs_closed < many.jobs_closed && few.written_off < many.written_off);
    }

    #[test]
    fn without_roads_to_the_region_shops_run_out_of_goods() {
        let [usual, cut] = shops(2_010, |city| {
            let width = city.world.terrain().grid.width;
            let gateways: Vec<_> = city.economy().gateways().map(|it| it.0).collect();
            for place in gateways {
                city.clear(place.cell(width)).unwrap();
            }
        });
        let count = |goods: [f64; GOODS]| goods.iter().sum::<f64>();
        assert_eq!(count(cut.flows.came), 0.0);
        assert!(count(cut.flows.used) < count(usual.flows.used));
        assert!(cut.flows.missed[&Limit::Goods] > 0.0, "{cut:?}");
    }
}
