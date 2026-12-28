//! All that players should know of now, and what was told before.

use std::collections::BTreeSet;

use prism_city::city::City;

use crate::alerts::{Alert, Remedy, crash_text};
use crate::panels::escape;

/// How many are kept of those that are over.
const KEPT: usize = 20;
/// Trouble that comes back within this many ticks was never really over.
const PAUSE: u64 = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub text: String,
    pub remedy: Remedy,
    /// The tick at which it was first seen.
    pub since: u64,
    /// The first tick at which it was gone.
    pub until: Option<u64>,
}

/// What players can mute, by the names of alerts without what is only a forecast.
const KINDS: [(&str, &str); 33] = [
    ("missed-debt-service", "Unpaid debt"),
    ("emergency", "Financial emergencies"),
    ("election-lost", "Lost elections"),
    ("referendum", "Referendums"),
    ("heat-wave", "Heat waves"),
    ("drought", "Droughts"),
    ("storm", "Storms"),
    ("fallen-trees", "Fallen trees"),
    ("bad-air", "Bad air"),
    ("earthquake", "Earthquakes"),
    ("flood", "Floods"),
    ("people-hurt", "People hurt by disasters"),
    ("flood-damage", "Damage after disasters"),
    ("flu", "Flu"),
    ("slump", "Bad times in the region"),
    ("shortage", "Scarce goods in the region"),
    ("power-breakdown", "Power breakdowns"),
    ("water-breakdown", "Water breakdowns"),
    ("waiting-jobs", "Waiting calls"),
    ("school-overcrowding", "Full schools"),
    ("service-quality", "Service quality"),
    ("waste-backlog", "Waste"),
    ("transit-crowding", "Full transit"),
    ("transit-fleet-short", "Missing transit vehicles"),
    ("transit-reliability", "Late transit"),
    ("grant-offer", "Offers of grants"),
    ("petition", "Petitions"),
    ("appeal", "Petitions of firms"),
    ("leaving", "People who leave"),
    ("protest", "Protests"),
    ("scandal", "Scandals in city hall"),
    ("opponent", "Opponents in elections"),
    (CRASH, "Crashes"),
];
/// What all crashes are together. Each has a name of its own.
pub const CRASH: &str = "crash";

/// The kind of news that something is, by its name.
pub fn kind(name: &str) -> &str {
    if name.starts_with("crash:") {
        return CRASH;
    }
    name.strip_suffix("-forecast").unwrap_or(name)
}

/// What players see of a kind.
fn title(kind: &str) -> Option<&'static str> {
    KINDS.iter().find(|it| it.0 == kind).map(|it| it.1)
}

/// Kinds of news that players do not want to hear of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Muted(BTreeSet<&'static str>);

impl Muted {
    /// From what `text` gave. Leaves out what the game does not know.
    pub fn read(text: &str) -> Self {
        let mut muted = Self::default();
        for kind in text.split_whitespace() {
            muted.set(kind, true);
        }
        muted
    }

    pub fn text(&self) -> String {
        let kinds: Vec<_> = self.0.iter().copied().collect();
        kinds.join(" ")
    }

    /// Whether players do not want to hear of news with this name.
    pub fn has(&self, name: &str) -> bool {
        self.0.contains(kind(name))
    }

    pub fn set(&mut self, kind: &str, is_muted: bool) {
        let known = KINDS.iter().find(|it| it.0 == kind);
        let Some(&(kind, _)) = known else { return };
        if is_muted {
            self.0.insert(kind);
        } else {
            self.0.remove(kind);
        }
    }

    fn html(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let kinds = KINDS.iter().filter(|it| self.0.contains(it.0));
        let items = kinds.map(|(kind, title)| {
            format!(
                r#"<li><p>{title}</p><button type="button" data-hear="{kind}" aria-label="Hear again: {title}">Hear again</button></li>"#
            )
        });
        let items: String = items.collect();
        format!(r#"<h3>Muted</h3><ul class="news muted">{items}</ul>"#)
    }
}

/// Of one session. It is not saved, as a loaded city tells of its troubles again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    now: Vec<Item>,
    /// The last one first.
    past: Vec<Item>,
    /// Newest first. Messages after an edit or a save, not standing problems.
    edits: Vec<(u64, String)>,
}

impl News {
    /// The most urgent first.
    pub fn now(&self) -> &[Item] {
        &self.now
    }

    /// The last one first.
    pub fn past(&self) -> &[Item] {
        &self.past
    }

    /// The problems of now that players want to hear of.
    pub fn heard<'a>(&'a self, muted: &'a Muted) -> impl Iterator<Item = &'a Item> {
        self.now.iter().filter(|it| !muted.has(&it.name))
    }

    /// Looks at the city again, of which `alerts` are all there are now.
    pub fn update(&mut self, city: &City, alerts: &[Alert]) {
        self.follow(troubles(city, alerts), city.tick);
    }

    fn follow(&mut self, troubles: Vec<Item>, tick: u64) {
        let mut before = std::mem::take(&mut self.now);
        for mut item in troubles {
            let known = before.iter().position(|it| it.name == item.name);
            if let Some(at) = known {
                item.since = before.remove(at).since;
            } else if let Some(at) = self.past.iter().position(|it| {
                let until = it.until.unwrap_or(0);
                it.name == item.name && tick.saturating_sub(until) < PAUSE
            }) {
                item.since = self.past.remove(at).since;
            }
            self.now.push(item);
        }
        for mut item in before {
            item.until = Some(tick);
            self.past.insert(0, item);
        }
        self.past.truncate(KEPT);
    }

    /// Changes if there are other pieces of news, but not if only their texts change.
    pub fn outline(&self, muted: &Muted) -> Vec<(String, Option<u64>)> {
        let past = self.past.iter().filter(|it| !muted.has(&it.name));
        let problems = self.heard(muted).chain(past);
        let problems = problems.map(|it| (it.name.clone(), it.until));
        let edits = self.edits.iter();
        let edits = edits.map(|(tick, text)| (text.clone(), Some(*tick)));
        problems.chain(edits).collect()
    }

    /// Remembers one message from an edit or a save. The newest is first.
    pub fn note(&mut self, tick: u64, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.edits.insert(0, (tick, text.to_owned()));
        self.edits.truncate(KEPT);
    }

    pub fn html(&self, muted: &Muted) -> String {
        let now: String = self.heard(muted).enumerate().map(now_html).collect();
        let now = if now.is_empty() {
            r#"<p class="legend">No problems right now.</p>"#.to_owned()
        } else {
            format!(r#"<ul class="news">{now}</ul>"#)
        };
        let past = self.past.iter().filter(|it| !muted.has(&it.name));
        let mut past: String = past.map(past_html).collect();
        if !past.is_empty() {
            past = format!(r#"<h3>Earlier</h3><ul class="news past">{past}</ul>"#);
        }
        now + &edits_html(&self.edits) + &past + &muted.html()
    }
}

fn edits_html(edits: &[(u64, String)]) -> String {
    if edits.is_empty() {
        return String::new();
    }
    let items = edits
        .iter()
        .map(|(tick, text)| format!("<li><p>{}</p><small>Tick {tick}</small></li>", escape(text)));
    let items: String = items.collect();
    format!(r#"<h3>Edits</h3><ul class="news edits">{items}</ul>"#)
}

fn now_html((at, item): (usize, &Item)) -> String {
    let button = match item.remedy {
        Remedy::Panel(..) => "Open the panel",
        Remedy::Layer(..) | Remedy::Parcels(_) => "Show on the map",
        Remedy::Place(_) | Remedy::Line(_) => "Go there",
    };
    let kind = kind(&item.name);
    let mute = title(kind).map(|title| {
        format!(
            r#" <button type="button" data-mute="{kind}" aria-label="Mute: {title}">Mute</button>"#
        )
    });
    let mute = mute.unwrap_or_default();
    format!(
        r#"<li><p id="news-{at}" data-news-text>{}</p><small>Since tick {}</small><button type="button" data-news="{}" aria-describedby="news-{at}">{button}</button>{mute}</li>"#,
        escape(&item.text),
        item.since,
        escape(&item.name)
    )
}

fn past_html(item: &Item) -> String {
    format!(
        "<li><p>{}</p><small>Tick {} to {}</small></li>",
        escape(&item.text),
        item.since,
        item.until.unwrap_or(item.since)
    )
}

/// The troubles there are now, as if they had just come.
fn troubles(city: &City, alerts: &[Alert]) -> Vec<Item> {
    let since = city.tick;
    let alerts = alerts.iter().map(|it| Item {
        name: it.name.to_owned(),
        text: it.text.clone(),
        remedy: it.remedy,
        since,
        until: None,
    });
    let width = city.world.terrain().grid.width;
    let crashes = city.crash_markers().into_iter().filter_map(|it| {
        Some(Item {
            text: crash_text(it.severity)?.to_owned(),
            remedy: Remedy::Place(it.y * width + it.x),
            name: it.id,
            since,
            until: None,
        })
    });
    alerts.chain(crashes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::overlays::{Layer, View};

    fn item(name: &str, text: &str) -> Item {
        Item {
            name: name.to_owned(),
            text: text.to_owned(),
            remedy: Remedy::Panel("city", None),
            since: 0,
            until: None,
        }
    }

    fn at(tick: u64, names: &[&str]) -> Vec<Item> {
        let items = names.iter().map(|name| Item {
            since: tick,
            ..item(name, &format!("{name} at {tick}"))
        });
        items.collect()
    }

    fn follow(news: &mut News, tick: u64, names: &[&str]) {
        news.follow(at(tick, names), tick);
    }

    #[test]
    fn news_keep_their_start_and_have_the_latest_text() {
        let mut news = News::default();
        follow(&mut news, 10, &["b"]);
        follow(&mut news, 20, &["a", "b"]);
        let now: Vec<_> = news.now().iter().map(|it| (&*it.text, it.since)).collect();
        assert_eq!(now, [("a at 20", 20), ("b at 20", 10)]);
        assert_eq!(news.past(), []);
    }

    #[test]
    fn what_is_over_is_told_as_the_past() {
        let mut news = News::default();
        follow(&mut news, 10, &["a", "b"]);
        follow(&mut news, 30, &["b"]);
        follow(&mut news, 40, &[]);
        assert_eq!(news.now(), []);
        let past = news.past().iter();
        let past: Vec<_> = past.map(|it| (&*it.name, it.since, it.until)).collect();
        assert_eq!(past, [("b", 10, Some(40)), ("a", 10, Some(30))]);
        for tick in 0..100 {
            follow(&mut news, 100 + tick, &[&format!("n{tick}")]);
        }
        assert_eq!(news.past().len(), KEPT);
        assert_eq!(news.past()[0].name, "n98");
    }

    #[test]
    fn trouble_that_comes_and_goes_is_one_piece_of_news() {
        let mut news = News::default();
        for tick in 0..20 {
            let names: &[&str] = if tick % 2 == 0 { &["a"] } else { &[] };
            follow(&mut news, tick, names);
        }
        follow(&mut news, 20, &["a"]);
        assert_eq!((news.now()[0].since, news.past().len()), (0, 0));
        follow(&mut news, 30, &[]);
        follow(&mut news, 30 + PAUSE, &["a"]);
        assert_eq!((news.now()[0].since, news.past().len()), (80, 1));
    }

    #[test]
    fn the_list_is_safe_and_changes_only_with_what_is_in_it() {
        let mut news = News::default();
        assert!(
            news.html(&Muted::default())
                .contains("No problems right now.")
        );
        news.follow(vec![item("a", "<b>")], 10);
        let html = news.html(&Muted::default());
        assert!(
            html.contains("&lt;b&gt;") && !html.contains("<b>"),
            "{html}"
        );
        assert!(html.contains(r#"data-news="a""#), "{html}");
        assert!(!html.contains("Earlier"));
        news.follow(Vec::new(), 90);
        let html = news.html(&Muted::default());
        assert!(
            html.contains("Earlier") && html.contains("Tick 0 to 90"),
            "{html}"
        );
        assert!(!html.contains("data-news="), "{html}");
    }

    #[test]
    fn a_real_city_has_news_with_layers_and_places_that_exist() {
        let mut city = City::living().ok().unwrap();
        let mut news = News::default();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..1_500 {
            city.step().unwrap();
            news.update(&city, &alerts(&city));
            for it in news.now() {
                seen.insert(it.name.split(':').next().unwrap().to_owned());
                match it.remedy {
                    Remedy::Layer(layer, name) => assert!(View::named(layer, name).is_some()),
                    Remedy::Place(cell) => assert!(cell < city.world.terrain().grid.len()),
                    Remedy::Panel(..) | Remedy::Line(_) | Remedy::Parcels(_) => {}
                }
                assert!(it.since <= city.tick);
                assert!(title(kind(&it.name)).is_some(), "{}", it.name);
            }
            let told = alerts(&city);
            assert!(
                told.iter()
                    .all(|it| news.now().iter().any(|now| now.name == it.name))
            );
        }
        assert!(seen.contains("flu") && seen.len() > 2, "{seen:?}");
        assert!(!news.past().is_empty());
        for name in ["quality", "education", "garbage"] {
            assert!(View::named(Layer::Service, name).is_some());
        }
        for name in ["crowding", "reliability"] {
            assert!(View::named(Layer::Transit, name).is_some());
        }
    }

    #[test]
    fn every_alert_has_a_kind_that_can_be_muted() {
        let alerts = include_str!("alerts.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let is_name = |it: &&str| {
            it.contains('-') && it.chars().all(|it| it.is_ascii_lowercase() || it == '-')
        };
        let names: Vec<_> = alerts.split('"').filter(is_name).collect();
        assert!(names.len() > 14, "{names:?}");
        // The page calls parts of panels and views like that too.
        let others = ["bond-status"];
        for name in names.iter().filter(|it| !others.contains(it)) {
            assert!(title(kind(name)).is_some(), "{name}");
        }
        assert_eq!(kind("storm-forecast"), "storm");
        assert_eq!(kind("crash:12:severe"), CRASH);
    }

    #[test]
    fn muted_news_do_not_count_and_can_be_heard_again() {
        let mut news = News::default();
        follow(&mut news, 10, &["flu-forecast", "storm", "crash:1:major"]);
        let mut muted = Muted::default();
        let before = news.outline(&muted);
        muted.set("flu", true);
        muted.set(CRASH, true);
        muted.set("unknown", true);
        let heard: Vec<_> = news.heard(&muted).map(|it| &*it.name).collect();
        assert_eq!(heard, ["storm"]);
        assert_eq!(news.now().len(), 3);
        assert_ne!(news.outline(&muted), before);
        assert!(muted.has("flu") && !muted.has("storm-forecast"));

        let html = news.html(&muted);
        assert!(html.contains(r#"data-mute="storm""#), "{html}");
        assert!(!html.contains("flu-forecast at 10"), "{html}");
        assert!(html.contains(r#"data-hear="flu""#), "{html}");
        assert!(html.contains(r#"data-hear="crash""#), "{html}");
        assert!(!html.contains("unknown"), "{html}");

        // The same goes for what is over.
        follow(&mut news, 100, &[]);
        let html = news.html(&muted);
        assert!(html.contains("storm at 10") && !html.contains("flu-forecast at 10"));

        assert_eq!(Muted::read(&muted.text()), muted);
        assert_eq!(Muted::read("flu <b> crash nothing"), muted);
        muted.set("flu", false);
        muted.set(CRASH, false);
        assert_eq!((muted.text(), Muted::read("")), (String::new(), muted));
    }

    #[test]
    fn edits_are_kept_apart_from_problems() {
        let mut news = News::default();
        news.note(4, "  City saved at tick 4. ");
        news.note(4, "<b>");
        news.note(5, "   ");
        follow(&mut news, 10, &["storm"]);
        assert_eq!(news.now().len(), 1);
        let html = news.html(&Muted::default());
        let edits = html.split("<h3>Edits</h3>").nth(1).expect("edits");
        assert!(edits.find("<b>") < edits.find("City saved"), "{html}");
        assert!(
            edits.contains("Tick 4") && !edits.contains("data-news"),
            "{html}"
        );
        assert!(html.contains(r#"data-news="storm""#), "{html}");
        assert!(!html.contains("No problems"));
        follow(&mut news, 11, &[]);
        assert!(news.html(&Muted::default()).contains("City saved"));
        for tick in 0..30 {
            news.note(tick, &format!("edit {tick}"));
        }
        let html = news.html(&Muted::default());
        assert!(html.contains(">edit 29</p>") && html.contains(">edit 10</p>"));
        assert!(!html.contains(">edit 9</p>") && !html.contains("City saved"));
        assert_eq!(html.matches("<h3>Edits</h3>").count(), 1);
    }
}
