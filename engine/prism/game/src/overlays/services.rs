//! How well services reach buildings.

use std::collections::BTreeSet;

use prism_city::city::City;
use prism_city::service_reports::LandfillReadiness;
use prism_city::waste_sites::LANDFILL_VOLUME;

use super::{Mark, Overlay, Place, known_share};
use crate::numbers::{fixed, plain, whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceView {
    Quality,
    Fire,
    Police,
    Healthcare,
    Education,
    Garbage,
    /// Whether waste depots could close.
    Landfills,
    /// What parks nearby are worth to homes.
    Parks,
    /// Who suffers in a heat wave.
    Heat,
    /// Who has the flu.
    Flu,
    /// Who has an illness that stays.
    Illness,
    /// What the worst flood puts under water.
    Floods,
    /// Which buildings an earthquake would harm the most.
    Earthquakes,
    /// Which buildings are run down, and what inspectors want.
    Condition,
    /// How dirty the air is.
    Air,
    /// How loud the streets around are.
    Noise,
    /// How full the power lines along the streets are, and who gets less because of it.
    PowerLines,
    /// The same for water pipes.
    WaterPipes,
    /// The same for heat, and who is cold.
    Heating,
    /// Where sewage soaked into the ground.
    DirtyGround,
}

/// How many waste depots the legend describes.
const DEPOTS_SHOWN: usize = 3;

pub fn overlay(city: &City, view: ServiceView) -> Overlay {
    let legend = match view {
        ServiceView::Quality => "Combined service quality: 0% unserved → 100% well served.",
        ServiceView::Fire => "Fire safety: 0% poor response/access → 100% strong protection.",
        ServiceView::Police => "Police safety: 0% poor response/access → 100% strong protection.",
        ServiceView::Healthcare => {
            "Healthcare access: 0% unreachable/saturated → 100% strong access."
        }
        ServiceView::Education => {
            "Education access: 0% unreachable/overcrowded → 100% strong access."
        }
        ServiceView::Garbage => {
            "Garbage cleanliness: 0% severe collection failure → 100% reliable collection."
        }
        ServiceView::Landfills => return landfills(city),
        ServiceView::Parks => return parks(city),
        ServiceView::Heat => return heat(city),
        ServiceView::Flu => return flu(city),
        ServiceView::Illness => return illness(city),
        ServiceView::Floods => return floods(city),
        ServiceView::Earthquakes => return earthquakes(city),
        ServiceView::Condition => return condition(city),
        ServiceView::Air => return air(city),
        ServiceView::Noise => return noise(city),
        ServiceView::PowerLines => return power_lines(city),
        ServiceView::WaterPipes => return water_pipes(city),
        ServiceView::Heating => return heating(city),
        ServiceView::DirtyGround => return dirty_ground(city),
    };
    let sites = city.sites();
    let marks = sites.iter().map(|site| {
        let quality = city.quality_at(site.cell);
        let quality = quality.map_or(0.0, |it| match view {
            ServiceView::Fire => it.fire_safety,
            ServiceView::Police => it.police_safety,
            ServiceView::Healthcare => it.healthcare_access,
            ServiceView::Education => it.education_access,
            ServiceView::Garbage => it.garbage_cleanliness,
            ServiceView::Quality
            | ServiceView::Landfills
            | ServiceView::Parks
            | ServiceView::Heat
            | ServiceView::Flu
            | ServiceView::Illness
            | ServiceView::Floods
            | ServiceView::Earthquakes
            | ServiceView::Condition
            | ServiceView::Air
            | ServiceView::Noise
            | ServiceView::PowerLines
            | ServiceView::WaterPipes
            | ServiceView::Heating
            | ServiceView::DirtyGround => it.combined,
        });
        Mark::share(site.cell, quality)
    });
    Overlay {
        legend: legend.to_owned(),
        marks: marks.collect(),
    }
}

/// Homes by what the parks nearby are worth to them, and parks by the room that is left.
fn parks(city: &City) -> Overlay {
    let access = city.park_access();
    if access.list().is_empty() {
        return Overlay {
            legend: "No parks. Build one beside a road near homes.".to_owned(),
            marks: Vec::new(),
        };
    }
    let sites = city.sites();
    let homes = sites.iter().filter(|it| it.definition.has_homes());
    let homes = homes.map(|it| Mark::share(it.cell, access.worth_at(city.streets(), it.cell)));
    let parks = access.list().iter().map(|park| {
        let room = park.kind.definition().capacity;
        Mark {
            place: Place::Cell(park.cell),
            value: known_share(1.0 - park.visitors / room),
            label: format!("{}/{}", whole(park.visitors), plain(room)),
        }
    });
    Overlay {
        legend: format!(
            "Parks within a walk: 0% none → 100% plenty. On parks: visitors/room. {} of {} residents can walk to one.",
            whole(access.served()),
            whole(city.population())
        ),
        marks: homes.chain(parks).collect(),
    }
}

/// Homes by the risk that people there run in the heat. The color tells how safe they are,
/// as in the other views.
fn heat(city: &City) -> Overlay {
    let when = if city.heat_wave().is_some() {
        "in the heat wave of now"
    } else {
        "if a heat wave came in summer"
    };
    let risks = city.heat_risks();
    let marks = risks.iter().map(|(&cell, risk)| Mark {
        value: known_share(1.0 - risk.score),
        ..Mark::share(cell, risk.score)
    });
    Overlay {
        legend: format!(
            "Heat risk at home {when}: 0% none → 100% extreme. Worse for older people, without power and without green nearby, better with open cooling centers."
        ),
        marks: marks.collect(),
    }
}

/// Homes by how many are ill. The color tells how healthy they are, as in the other views.
fn flu(city: &City) -> Overlay {
    let homes = city.households().housed().keys().map(|it| it.address.cell);
    let homes: BTreeSet<_> = homes.collect();
    let marks = homes.into_iter().map(|cell| {
        let sick = city.flu().at(cell).sick;
        Mark {
            // A quarter of a building is a lot at once.
            value: known_share(1.0 - 4.0 * sick),
            ..Mark::share(cell, sick)
        }
    });
    Overlay {
        legend: "Residents with flu: 0% healthy → 25% or more are ill.".to_owned(),
        marks: marks.collect(),
    }
}

/// Homes by how many have an illness that stays. The color tells how healthy they are.
fn illness(city: &City) -> Overlay {
    let marks = city
        .patients_at_home()
        .into_iter()
        .map(|(cell, here)| Mark {
            value: known_share(1.0 - 4.0 * here.share()),
            ..Mark::share(cell, here.share())
        });
    Overlay {
        legend: "Residents with a long-term illness: 0% healthy → 25% or more are ill.".to_owned(),
        marks: marks.collect(),
    }
}

/// Land by how deep the worst flood puts it under water. The color tells how safe it is, as
/// in the other views.
fn floods(city: &City) -> Overlay {
    /// More water is not worse, in meters.
    const DEEPEST: f64 = 1.5;
    let legend = if !city.is_by_water() {
        "There is no river or lake here that could rise."
    } else if city.flood_barriers().is_on_call() {
        "Water in the worst flood, with barriers: a little → 1.5 m or more. The rest stays dry."
    } else {
        "Water in the worst flood, without barriers: a little → 1.5 m or more. The rest stays dry."
    };
    let risks = city.flood_risks();
    let marks = risks.iter().map(|(&cell, &depth)| Mark {
        place: Place::Cell(cell),
        value: known_share(1.0 - depth / DEEPEST),
        label: format!("{} m", fixed(depth.max(0.1), 1)),
    });
    Overlay {
        legend: legend.to_owned(),
        marks: marks.collect(),
    }
}

/// Buildings by how much harm an earthquake would do to them, compared with a new one on
/// firm soil.
fn earthquakes(city: &City) -> Overlay {
    /// More harm than this is not worse.
    const MOST: f64 = 2.5;
    let cells = city.buildings().on_lots().keys();
    let marks = cells.filter_map(|&cell| {
        let risk = city.quake_risk(city.standing_at(cell)?);
        Some(Mark {
            place: Place::Cell(cell),
            value: known_share(1.0 - risk / MOST),
            label: format!("{}×", fixed(risk, 1)),
        })
    });
    Overlay {
        legend: "Harm by earthquakes: 1.0× is a new building on usual ground. Soft ground and bad condition do more harm, and safer buildings take half.".to_owned(),
        marks: marks.collect(),
    }
}

/// Buildings by their condition. Those that inspectors want to be repaired stand out.
fn condition(city: &City) -> Overlay {
    /// Hardly any building gets worse than this.
    const WORST: f64 = 40.0;
    let orders = city.inspections().orders();
    let cells = city.buildings().on_lots().keys();
    let marks = cells.filter_map(|&cell| {
        let building = city.standing_at(cell)?;
        let condition = building.lifecycle.condition;
        let order = if orders.contains_key(&building.id) {
            "!"
        } else {
            ""
        };
        Some(Mark {
            place: Place::Cell(cell),
            value: known_share((condition - WORST) / (100.0 - WORST)),
            label: format!("{}{order}", whole(condition)),
        })
    });
    Overlay {
        legend: "Condition of buildings: 40 run down → 100 as new. Inspectors want those with ! to be repaired.".to_owned(),
        marks: marks.collect(),
    }
}

/// The land by how dirty the air is. Where it is clean enough, nothing is drawn.
fn air(city: &City) -> Overlay {
    /// Less than this is not worth a color.
    const LEAST: f64 = 5.0;
    /// More than this is not worse.
    const MOST: f64 = 75.0;
    let air = city.air();
    let cells = (0..city.world.terrain().grid.len()).map(|cell| (cell, air.index(cell)));
    let marks = cells.filter(|it| it.1 >= LEAST).map(|(cell, index)| Mark {
        place: Place::Cell(cell),
        value: known_share(1.0 - index / MOST),
        label: fixed(index, 0),
    });
    Overlay {
        legend: format!(
            "Dirty air: 5 clean → 75 or more very bad. The wind comes from the {}. Rain, trees and parks clean the air.",
            city.wind().name()
        ),
        marks: marks.collect(),
    }
}

/// The land by how loud it is. Where it is quiet enough, nothing is drawn.
fn noise(city: &City) -> Overlay {
    /// Less than this is not worth a color.
    const LEAST: f64 = 10.0;
    /// More than this is not worse.
    const MOST: f64 = 90.0;
    let noise = city.noise_everywhere().into_iter().enumerate();
    let marks = noise.filter(|it| it.1 >= LEAST).map(|(cell, index)| Mark {
        place: Place::Cell(cell),
        value: known_share(1.0 - index / MOST),
        label: fixed(index, 0),
    });
    Overlay {
        legend: "Noise of streets: 10 quiet → 90 or more very loud. Buildings, trees and parks keep some of it out.".to_owned(),
        marks: marks.collect(),
    }
}

/// Streets by the room that is left in what lies along them.
fn along_streets(used: &[(usize, f64)]) -> impl Iterator<Item = Mark> {
    used.iter().map(|&(cell, used)| Mark {
        value: known_share(1.0 - used),
        ..Mark::share(cell, used)
    })
}

/// The same as `power_lines` for water.
fn water_pipes(city: &City) -> Overlay {
    let Some(water) = city.last_water() else {
        return Overlay {
            legend: "Water pipes: pending the next pass.".to_owned(),
            marks: Vec::new(),
        };
    };
    let cut: Vec<_> = water.buildings.iter().filter(|it| it.is_cut).collect();
    let buildings = cut.iter().map(|it| Mark::share(it.cell, it.ratio));
    Overlay {
        legend: format!(
            "Water pipes along streets: 0% empty → 100% full. {} buildings get less water because a pipe on the way is full. Wider streets have wider pipes and sewers.",
            cut.len()
        ),
        marks: along_streets(&water.pipes).chain(buildings).collect(),
    }
}

/// Buildings by the heat that they get from plants, and the pipes to them.
fn heating(city: &City) -> Overlay {
    let pass = city.heat_pass();
    let buildings = pass.shares.iter();
    let buildings = buildings.map(|(&cell, &share)| Mark::share(cell, share));
    let cold = pass.shares.keys();
    let cold = cold.filter(|&&cell| city.heating().cold(cell) > 0.0);
    Overlay {
        legend: format!(
            "Heating: the share of its heat that each building gets from plants, 0% → 100%, and how full the pipes are. The others use power for heaters. {} buildings are cold. Nobody heats in warm months.",
            cold.count()
        ),
        marks: along_streets(&pass.pipes).chain(buildings).collect(),
    }
}

fn dirty_ground(city: &City) -> Overlay {
    let marks = city.soil().list().map(|(cell, dirt)| Mark {
        value: known_share(1.0 - dirt),
        ..Mark::share(cell, dirt)
    });
    Overlay {
        legend: "Dirty ground: 0% clean → 100% very bad. Sewage that no plant takes soaks into it, runs downhill, and fades over years.".to_owned(),
        marks: marks.collect(),
    }
}

/// Streets by the room that is left in their power lines, and buildings that get less
/// because a line is full.
fn power_lines(city: &City) -> Overlay {
    let lines = city.power_lines();
    let streets = along_streets(&lines.used);
    let cut = lines.cut.iter();
    let cut = cut.map(|&cell| Mark::share(cell, city.supplied(cell).0));
    Overlay {
        legend: format!(
            "Power lines along streets: 0% empty → 100% full. {} buildings get less power because a line on the way is full. Wider streets carry more. {} units get lost on the way.",
            lines.cut.len(),
            whole(lines.lost)
        ),
        marks: streets.chain(cut).collect(),
    }
}

/// Waste with up to two digits after the point.
fn units(waste: f64) -> String {
    if waste > 0.0 && waste < 0.01 {
        return "<0.01".to_owned();
    }
    let text = fixed(waste, 2);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_owned()
}

fn landfill_mark(depot: &LandfillReadiness) -> Mark {
    let (value, label) = if depot.queued > 0.0 || depot.buried > 0.0 {
        (0.0, "Waste on site")
    } else if depot.lacks_replacement() {
        (0.5, "No spare")
    } else {
        (1.0, "Review")
    };
    Mark {
        place: Place::Cell(depot.cell),
        value,
        label: label.to_owned(),
    }
}

fn blockers(depot: &LandfillReadiness) -> Vec<&'static str> {
    let blockers = [
        (depot.queued > 0.0, "queued waste to divert"),
        (depot.buried > 0.0, "buried waste remains"),
        (depot.lacks_replacement(), "no spare room after diversion"),
    ];
    let blockers = blockers.into_iter().filter(|&(is_there, _)| is_there);
    blockers.map(|(_, name)| name).collect()
}

fn landfills(city: &City) -> Overlay {
    let depots = city.landfill_readiness();
    if depots.is_empty() {
        return Overlay {
            legend:
                "No civic waste depots. Place a Waste depot to assess modeled closure readiness."
                    .to_owned(),
            marks: Vec::new(),
        };
    }
    let marks = depots.iter().map(landfill_mark).collect();

    // Those with the most trouble first.
    let mut worst: Vec<_> = depots.iter().map(|it| (it, blockers(it))).collect();
    worst.sort_by_key(|(_, blockers)| std::cmp::Reverse(blockers.len()));
    let width = city.world.terrain().grid.width;
    let described = worst.iter().take(DEPOTS_SHOWN).map(|(depot, blockers)| {
        format!(
            "({}, {}) {} queued · {}/{} deposited · {} spare elsewhere. {}.",
            depot.cell % width,
            depot.cell / width,
            units(depot.queued),
            units(depot.buried),
            plain(LANDFILL_VOLUME),
            units(depot.room_elsewhere),
            if blockers.is_empty() {
                "No modeled storage blocker".to_owned()
            } else {
                blockers.join(", ")
            }
        )
    });
    let mut described: Vec<_> = described.collect();
    if depots.len() > DEPOTS_SHOWN {
        described.push(format!("+{} other depots.", depots.len() - DEPOTS_SHOWN));
    }
    Overlay {
        legend: format!(
            "Waste units. {} Storage estimate, not a closure approval. Haul access and staffing are not assessed.",
            described.join(" ")
        ),
        marks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_lines_show_how_full_they_are() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..10 {
            city.step().unwrap();
        }
        let shown = overlay(&city, ServiceView::PowerLines);
        assert!(!shown.marks.is_empty());
        assert!(
            shown.legend.contains("0 buildings get less"),
            "{}",
            shown.legend
        );
        for mark in &shown.marks {
            let Place::Cell(cell) = mark.place else {
                panic!("lines are along streets");
            };
            assert!(city.roads().cells()[cell].is_some());
        }
    }
}
