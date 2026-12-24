//! All that players should know of now, and what was told before.

use prism_city::city::City;

use crate::alerts::{Remedy, alerts, crash_text};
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

/// Of one session. It is not saved, as a loaded city tells of its troubles again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    now: Vec<Item>,
    /// The last one first.
    past: Vec<Item>,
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

    /// Looks at the city again.
    pub fn update(&mut self, city: &City) {
        self.follow(troubles(city), city.tick);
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
    pub fn outline(&self) -> Vec<(String, Option<u64>)> {
        let all = self.now.iter().chain(&self.past);
        all.map(|it| (it.name.clone(), it.until)).collect()
    }

    pub fn html(&self) -> String {
        let now: String = self.now.iter().enumerate().map(now_html).collect();
        let now = if now.is_empty() {
            r#"<p class="legend">No problems right now.</p>"#.to_owned()
        } else {
            format!(r#"<ul class="news">{now}</ul>"#)
        };
        if self.past.is_empty() {
            return now;
        }
        let past: String = self.past.iter().map(past_html).collect();
        format!(r#"{now}<h3>Earlier</h3><ul class="news past">{past}</ul>"#)
    }
}

fn now_html((at, item): (usize, &Item)) -> String {
    let button = match item.remedy {
        Remedy::Panel(..) => "Open the panel",
        Remedy::Layer(..) => "Show on the map",
        Remedy::Place(_) => "Go there",
    };
    format!(
        r#"<li><p id="news-{at}" data-news-text>{}</p><small>Since tick {}</small><button type="button" data-news="{}" aria-describedby="news-{at}">{button}</button></li>"#,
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
fn troubles(city: &City) -> Vec<Item> {
    let since = city.tick;
    let alerts = alerts(city).into_iter().map(|it| Item {
        name: it.name.to_owned(),
        text: it.text,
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
        assert!(news.html().contains("No problems right now."));
        news.follow(vec![item("a", "<b>")], 10);
        let html = news.html();
        assert!(
            html.contains("&lt;b&gt;") && !html.contains("<b>"),
            "{html}"
        );
        assert!(html.contains(r#"data-news="a""#), "{html}");
        assert!(!html.contains("Earlier"));
        news.follow(Vec::new(), 90);
        let html = news.html();
        assert!(
            html.contains("Earlier") && html.contains("Tick 0 to 90"),
            "{html}"
        );
        assert!(!html.contains("<button"), "{html}");
    }

    #[test]
    fn a_real_city_has_news_with_layers_and_places_that_exist() {
        let mut city = City::living().ok().unwrap();
        let mut news = News::default();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..1_500 {
            city.step().unwrap();
            news.update(&city);
            for it in news.now() {
                seen.insert(it.name.split(':').next().unwrap().to_owned());
                match it.remedy {
                    Remedy::Layer(layer, name) => assert!(View::named(layer, name).is_some()),
                    Remedy::Place(cell) => assert!(cell < city.world.terrain().grid.len()),
                    Remedy::Panel(..) => {}
                }
                assert!(it.since <= city.tick);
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
}
