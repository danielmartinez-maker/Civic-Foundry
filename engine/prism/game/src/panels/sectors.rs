//! What the sectors of the economy have, what came and went, and what keeps them from more.

use prism_city::city::City;
use prism_city::economy::sector_books::limits;
use prism_domain::economy::Sector;
use prism_domain::sectors::{Limit, SectorBook};

use super::economy::sector_name;
use super::escape;
use super::rows::{Row, joined, percent, rows_html};
use crate::numbers::{fixed, grouped};

/// Less of a good is not worth a word.
const TRACE: f64 = 0.05;
/// What a sector missed less than this share of its work for is not worth one either.
const LITTLE: f64 = 0.005;

/// Between the last two times that firms settled their accounts.
pub fn html(city: &City) -> String {
    let sectors = city.economy().sectors();
    let text = if sectors.is_empty() {
        "Firms settle their accounts every 5 months. Then you can see here what each sector had, got and used, and what kept it from doing more."
    } else {
        "What each sector had, got and used in the 5 months before firms last settled their accounts, and what kept it from doing more."
    };
    let sectors: String = sectors
        .iter()
        .map(|(&sector, book)| one(city, sector, book))
        .collect();
    format!(r#"<p class="legend">{text}</p>{sectors}"#)
}

fn one(city: &City, sector: Sector, book: &SectorBook) -> String {
    let reasons = reasons(book);
    let done = 1.0 - limits(&book.flows).iter().map(|it| it.1).sum::<f64>();
    let summary = if book.flows.possible > 0.0 {
        let reason = reasons
            .first()
            .map(|it| format!(", mostly held back by {}", it.0));
        format!(
            "{} of its work done{}",
            percent(done),
            reason.unwrap_or_default()
        )
    } else {
        "no work yet".to_owned()
    };
    let reasons = reasons
        .iter()
        .map(|(name, share)| format!("{name} {}", percent(*share)));
    let mut rows = vec![
        Row::new("Work not done", joined(reasons, "None")),
        Row::new("Firms and jobs", jobs(book)),
    ];
    let goods = city.economy().goods().list();
    rows.extend(goods.filter_map(|(commodity, good)| {
        let moves = goods_moved(book, commodity as usize)?;
        Some(Row::new(good.name, moves))
    }));
    rows.push(Row::new("Equipment", equipment(book)));
    rows.push(Row::new("Cash", cash(book)));
    rows.push(Row::new("Debt", debt(book)));
    format!(
        "<details><summary>{}: {}</summary>{}</details>",
        escape(sector_name(sector)),
        escape(&summary),
        rows_html(&rows)
    )
}

fn reasons(book: &SectorBook) -> Vec<(&'static str, f64)> {
    let limits = limits(&book.flows).into_iter();
    let limits = limits.filter(|it| it.1 >= LITTLE);
    limits
        .map(|(limit, share)| (reason(limit), share))
        .collect()
}

fn reason(limit: Limit) -> &'static str {
    match limit {
        Limit::Workers => "open jobs",
        Limit::Illness => "ill workers",
        Limit::Utilities => "lack of power or water",
        Limit::Services => "poor city services",
        Limit::Goods => "missing goods",
        Limit::Room => "full stores",
        Limit::Buyers => "too few buyers",
        Limit::Equipment => "worn-out equipment",
    }
}

fn jobs(book: &SectorBook) -> String {
    let now = &book.after;
    let start = format!(
        "{} firms, {} of {} jobs filled",
        now.firms, now.workers, now.jobs
    );
    let count = |count: u64, what: &str| (count > 0).then(|| format!("{count} jobs {what}"));
    let changes = [
        count(book.flows.jobs_opened, "opened"),
        count(book.flows.jobs_closed, "closed"),
    ];
    joined([Some(start)].into_iter().chain(changes).flatten(), "None")
}

/// `None` if a sector has nothing to do with these goods.
fn goods_moved(book: &SectorBook, good: usize) -> Option<String> {
    let flows = &book.flows;
    let (before, after) = (book.before.goods[good], book.after.goods[good]);
    let moves = [
        (flows.came[good], "came"),
        (flows.made[good], "made"),
        (flows.used[good], "used or sold"),
        (flows.sent[good], "sent away"),
        (flows.lost[good], "lost"),
    ];
    let is_known = |units: f64| units >= TRACE;
    if !is_known(before) && !is_known(after) && !moves.iter().any(|it| is_known(it.0)) {
        return None;
    }
    let units = |units: f64| fixed(units, usize::from(units < 100.0));
    let moves = moves.into_iter().filter(|it| is_known(it.0));
    let moves = moves.map(|(amount, what)| format!("{} {what}", units(amount)));
    let ends = format!("{} units, before {}", units(after), units(before));
    Some(joined([ends].into_iter().chain(moves), ""))
}

fn equipment(book: &SectorBook) -> String {
    let flows = &book.flows;
    changes(
        [book.before.equipment, book.after.equipment],
        [
            (flows.bought, "bought or brought"),
            (flows.worn, "worn out"),
            (flows.scrapped, "scrapped"),
        ],
    )
}

fn cash(book: &SectorBook) -> String {
    let flows = &book.flows;
    changes(
        [book.before.cash, book.after.cash],
        [
            (flows.earned, "earned"),
            (flows.spent, "spent"),
            (flows.paid_out, "to owners of closed firms"),
        ],
    )
}

fn debt(book: &SectorBook) -> String {
    let flows = &book.flows;
    changes(
        [book.before.debt, book.after.debt],
        [
            (flows.borrowed, "borrowed"),
            (flows.repaid, "repaid"),
            (flows.written_off, "never repaid"),
        ],
    )
}

/// Cents before and after, and what changed them.
fn changes([before, after]: [i64; 2], moves: [(i64, &str); 3]) -> String {
    let moves = moves.into_iter().filter(|it| it.0 != 0);
    let moves = moves.map(|(cents, what)| format!("{} {what}", dollars(cents)));
    let ends = format!("{}, before {}", dollars(after), dollars(before));
    joined([ends].into_iter().chain(moves), "")
}

fn dollars(cents: i64) -> String {
    format!("${}", grouped(cents as f64 / 100.0, 0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_holds_a_sector_back() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("Then you can see here"));
        while city.tick < 1_300 {
            city.step().unwrap();
        }
        let text = html(&city);
        assert!(text.contains("<summary>Retail: "), "{text}");
        assert!(
            text.contains("of its work done, mostly held back by "),
            "{text}"
        );
        assert!(
            text.contains("jobs filled") && text.contains("worn out"),
            "{text}"
        );
    }

    #[test]
    fn a_sector_without_any_goods_has_no_rows_for_them() {
        let mut book = SectorBook::default();
        assert_eq!(goods_moved(&book, 0), None);
        assert_eq!(reasons(&book), []);
        (book.before.goods[0], book.flows.used[0]) = (4.0, 4.0);
        let text = goods_moved(&book, 0).unwrap();
        assert_eq!(text, "0.0 units, before 4.0 · 4.0 used or sold");
    }
}
