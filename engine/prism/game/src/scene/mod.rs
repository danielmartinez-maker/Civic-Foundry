//! What the map looks like, from `src/rendering/`. Nothing here changes the city.

pub mod art;
pub mod camera;
pub mod charts;
pub mod daylight;
pub mod drawing;
pub mod extras;
pub mod garage;
pub mod ground;
pub mod look;
pub mod marks;
pub mod mesh;
pub mod motion;
pub mod palette;
pub mod rides;
pub mod show;
pub mod sprites;
pub mod street_life;
pub mod view;
pub mod works;

use prism_city::city::City;

use crate::numbers::plain;
use art::{Catalog, ground_name};
use camera::Point;
use drawing::{Outline, Paint, Shape};
use show::{Part, Show};
use sprites::{Block, Sprite, Stand, StandIn};
use street_life::{Pose, Walks};

/// All that is on the map, one per line, for comparisons with the game: what it is, its
/// name, its picture, its place and what else there is to say.
pub fn text(city: &City, art: &Catalog, walks: &mut Walks, turn: usize, ms: f64) -> String {
    let stand = Stand { city, art, turn };
    let vehicles = stand.vehicles();
    let mut lines = Vec::new();
    let layers = [
        ("ground", stand.ground()),
        ("road", stand.roads()),
        ("object", stand.objects()),
    ];
    for (layer, sprites) in &layers {
        lines.extend(sprites.iter().map(|it| sprite_text(art, layer, it)));
    }
    lines.extend(vehicles.iter().map(|it| sprite_text(art, "vehicle", it)));
    let pose = |what: &str, name: String, pose: Pose, more: String| {
        let (x, y) = (plain(pose.at.x), plain(pose.at.y));
        let picture = art.name(pose.picture);
        let opacity = plain(pose.opacity);
        format!("{what}\t{name}\t{picture}\t{x}\t{y}\t{opacity}\t{more}")
    };
    for (number, stroll) in street_life::strolls(city).iter().enumerate() {
        let seed = stroll.seed.to_string();
        lines.push(pose(
            "stroll",
            number.to_string(),
            stroll.pose(ms, turn),
            seed,
        ));
    }
    for (party, traveler) in walks.now(city, vehicles.iter(), turn) {
        let more = format!("{}\t{}", traveler.step, traveler.doing.name());
        lines.push(pose("journey", party.trip.to_string(), traveler.pose, more));
    }
    lines.join("\n")
}

fn sprite_text(art: &Catalog, layer: &str, sprite: &Sprite) -> String {
    let stand_in = match sprite.stand_in {
        StandIn::Nothing => "none".to_owned(),
        StandIn::Ground(biome) => format!("terrain {}", ground_name(biome)),
        StandIn::Road(kind) => format!("road {}", kind.name()),
        StandIn::Dot(color, radius) => format!("vehicle #{color:06x} {}", plain(radius)),
        StandIn::Block(block, height) => {
            let block = match block {
                Block::Zone(zone) => zone.name(),
                Block::Construction => "construction",
                Block::Civic => "civic",
                Block::Utility => "utility",
                Block::Park => "park",
            };
            format!("block {block} {}", plain(height))
        }
    };
    let ahead = sprite.ahead.map_or(String::new(), |ahead| {
        format!("{} {} {}", ahead.cell, plain(ahead.ticks), sprite.side)
    });
    [
        layer,
        &sprite.key,
        art.name(sprite.picture),
        &plain(sprite.at.x),
        &plain(sprite.at.y),
        &stand_in,
        if sprite.is_queued { "queued" } else { "" },
        &ahead,
    ]
    .join("\t")
}

/// What [`Show::frame`] has, one per line, for tests.
pub fn frame_text(show: &Show, is_new: bool) -> String {
    let camera = &show.camera;
    let pan = camera.pan();
    let head = [
        plain(pan.x),
        plain(pan.y),
        plain(camera.zoom()),
        camera.turn().to_string(),
        is_new.to_string(),
    ];
    let mut lines = vec![head.join(" ")];
    let picture = |picture, at: Point| {
        let name = show.art.name(picture);
        format!("{name} {} {}", plain(at.x), plain(at.y))
    };
    for part in show.frame() {
        match part {
            Part::Tiles(tiles) => lines.extend(tiles.iter().map(|tile| {
                let picture = picture(tile.picture, tile.at);
                format!("tile {picture} {:06x}", tile.tint)
            })),
            Part::Picture(it, at, opacity) => {
                lines.push(format!("picture {} {}", picture(it, at), plain(opacity)));
            }
            Part::Shown(shown) => {
                let picture = picture(shown.picture, shown.at);
                lines.push(format!("shown {picture} {}", plain(shown.opacity)));
            }
            Part::Drawing(drawing, at, scale) | Part::Bright(drawing, at, scale) => {
                let place = format!("map {} {} {scale}", plain(at.x), plain(at.y));
                lines.extend(drawing.0.iter().flat_map(|it| shape_text(&place, it)));
            }
            Part::Kept(kept) => {
                let shapes = kept.drawing.0.iter();
                lines.extend(shapes.flat_map(|it| shape_text("map 0 0 1", it)));
            }
            Part::Glows(glows) => lines.extend(glows.iter().map(|it| {
                let (x, y) = (plain(it.at.x), plain(it.at.y));
                format!("glow {x} {y} {:06x} {}", it.color, plain(it.strength))
            })),
            Part::Fixed(drawing) => {
                lines.extend(drawing.0.iter().flat_map(|it| shape_text("screen", it)));
            }
        }
    }
    lines.join("\n")
}

fn shape_text(place: &str, shape: &Shape) -> Vec<String> {
    let points = |points: &[Point]| {
        let points = points
            .iter()
            .map(|it| format!("{} {}", plain(it.x), plain(it.y)));
        points.collect::<Vec<_>>().join(" ")
    };
    let outline = match &shape.outline {
        Outline::Lines(lines) => {
            let lines = lines.iter().map(|line| format!("line {}", points(line)));
            lines.collect::<Vec<_>>().join(" ")
        }
        Outline::Polygon(corners) => format!("poly {}", points(corners)),
        Outline::Ellipse(at, x, y) => {
            format!("ellipse {} {} {}", points(&[*at]), plain(*x), plain(*y))
        }
        Outline::Haze(at, x, y) => {
            format!("haze {} {} {}", points(&[*at]), plain(*x), plain(*y))
        }
        Outline::Rectangle(at, width, height) => {
            format!(
                "rect {} {} {}",
                points(&[*at]),
                plain(*width),
                plain(*height)
            )
        }
    };
    let paint = |paint: Paint| format!("{:06x} {}", paint.color, plain(paint.opacity));
    let fill = shape
        .fill
        .map(|it| format!("{place} fill {} {outline}", paint(it)));
    let stroke = shape.stroke.map(|it| {
        let cap = if it.has_round_ends { "round" } else { "butt" };
        let width = plain(it.width);
        format!("{place} stroke {} {width} {cap} {outline}", paint(it.paint))
    });
    fill.into_iter().chain(stroke).collect()
}
