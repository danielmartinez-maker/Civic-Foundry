//! Fits newly made parcels to the ones a city already has.
//!
//! Every change of a road or zone makes all parcels anew. One whose outline is unchanged
//! stays the parcel it was. The rest get new identities, and an entry in the city's land
//! history says what they replaced.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::error::P2AError;
use crate::js_math::round;

use super::geometry::{PolygonOperation, combine_polygons};
use super::graph::CadastralGraph;
use super::id_order::id_key;
use super::types::{
    CadastralSnapshot, Parcel, ParcelEdgeKind, ParcelLineageEvent, ParcelLineageKind, PolygonRing,
    WorldPoint,
};

#[derive(Clone, Debug, PartialEq)]
pub enum SurveyRefusal {
    /// A parcel that must stay as it is would change its outline.
    ProtectedParcel,
    /// The parcels cannot be made or do not fit together.
    Invalid(P2AError),
}

impl From<P2AError> for SurveyRefusal {
    fn from(error: P2AError) -> Self {
        Self::Invalid(error)
    }
}

/// The same for two rings that trace one outline, whatever their start,
/// direction and points along straight sides.
type Outline = Vec<(u64, u64)>;

/// The city's parcels after a change, or `None` if they stay as they are.
///
/// `made` are the parcels that the roads and zones now make. Parcels with
/// easements are protected, like the ones in `protected`.
pub fn resurvey(
    current: &CadastralGraph,
    made: CadastralSnapshot,
    protected: &BTreeSet<String>,
    tick: u64,
) -> Result<Option<CadastralGraph>, SurveyRefusal> {
    let made = CadastralGraph::try_from_snapshot(made)?;
    if current.list_parcels().is_empty() && current.list_lineage().is_empty() {
        // Only a virgin survey can accept the generated identifiers as-is.
        // A cleared city still owns its land history and retired identifiers.
        return Ok(Some(made));
    }
    let current_outlines = outlines(current)?;
    let made_outlines = outlines(&made)?;
    if already_covers(current, &current_outlines, &made, &made_outlines)? {
        return Ok(None);
    }

    let kept = kept_parcels(&current_outlines, &made_outlines);
    let kept_ids: HashSet<&str> = kept.values().copied().collect();
    let with_easement = current
        .list_easements()
        .iter()
        .flat_map(|easement| &easement.parcel_ids);
    if protected
        .iter()
        .chain(with_easement)
        .any(|id| !kept_ids.contains(id.as_str()))
    {
        return Err(SurveyRefusal::ProtectedParcel);
    }

    let names = name_parcels(current, &made, &kept, tick);
    let mut next = made.snapshot();
    rename(&mut next, &names, current);
    next.easements = current.list_easements().to_vec();
    next.lineage = current.list_lineage().to_vec();
    let retired = current.list_parcels().iter().map(|parcel| &parcel.id);
    let is_new = |id: &&String| !kept_ids.contains(id.as_str());
    let source_parcel_ids = sorted(retired.filter(is_new));
    let resulting_parcel_ids = sorted(next.parcels.iter().map(|parcel| &parcel.id).filter(is_new));
    if !source_parcel_ids.is_empty() || !resulting_parcel_ids.is_empty() {
        next.lineage.push(ParcelLineageEvent {
            id: next_event_id(&next.lineage),
            tick,
            kind: ParcelLineageKind::BoundaryAdjustment,
            source_parcel_ids,
            resulting_parcel_ids,
        });
    }
    Ok(Some(CadastralGraph::try_from_snapshot(next)?))
}

/// The outline of each parcel, by identifier.
fn outlines(graph: &CadastralGraph) -> Result<HashMap<&str, Outline>, P2AError> {
    graph
        .list_parcels()
        .iter()
        .map(|parcel| {
            let ring = graph.parcel_polygon(&parcel.id)?;
            Ok((parcel.id.as_str(), outline(ring)))
        })
        .collect()
}

/// Whether the current parcels are the ones made, except for splits and
/// assemblies that players and developers have made of them since.
fn already_covers(
    current: &CadastralGraph,
    current_outlines: &HashMap<&str, Outline>,
    made: &CadastralGraph,
    made_outlines: &HashMap<&str, Outline>,
) -> Result<bool, P2AError> {
    if frontage_roads(current) != frontage_roads(made) {
        return Ok(false);
    }
    let known: HashSet<_> = current_outlines.values().collect();
    let wanted: HashSet<_> = made_outlines.values().collect();
    let mut parents = HashSet::new();
    for parcel in current.list_parcels() {
        let ids = || parcel.historical_parent_ids.iter().map(String::as_str);
        if !wanted.contains(&current_outlines[parcel.id.as_str()])
            && !ids().any(|id| made_outlines.contains_key(id))
        {
            return Ok(false);
        }
        parents.extend(ids());
    }
    if made_outlines
        .iter()
        .any(|(id, outline)| !known.contains(outline) && !parents.contains(id))
    {
        return Ok(false);
    }
    // Last, because it takes by far the longest.
    is_same_land(current, current_outlines, made, made_outlines)
}

/// Whether each zoning district has the same land in both.
fn is_same_land(
    current: &CadastralGraph,
    current_outlines: &HashMap<&str, Outline>,
    made: &CadastralGraph,
    made_outlines: &HashMap<&str, Outline>,
) -> Result<bool, P2AError> {
    let mut current_districts = district_parcels(current);
    let mut made_districts = district_parcels(made);
    let districts: BTreeSet<_> = current_districts
        .keys()
        .chain(made_districts.keys())
        .copied()
        .collect();
    for district in districts {
        let mut before = current_districts.remove(district).unwrap_or_default();
        let mut after = made_districts.remove(district).unwrap_or_default();
        // Parcels never overlap. So what both have in common makes no difference, and most
        // often that is all.
        let known: HashSet<_> = before.iter().map(|it| &current_outlines[&*it.id]).collect();
        let wanted: HashSet<_> = after.iter().map(|it| &made_outlines[&*it.id]).collect();
        before.retain(|it| !wanted.contains(&current_outlines[&*it.id]));
        after.retain(|it| !known.contains(&made_outlines[&*it.id]));
        if district_outlines(current, &before)? != district_outlines(made, &after)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn frontage_roads(graph: &CadastralGraph) -> HashSet<&str> {
    graph
        .list_edges()
        .iter()
        .filter(|edge| edge.kind == ParcelEdgeKind::StreetFrontage)
        .filter_map(|edge| edge.road_ref.as_deref())
        .collect()
}

/// Index each district once without changing the order of its parcels.
fn district_parcels(graph: &CadastralGraph) -> BTreeMap<&str, Vec<&Parcel>> {
    let mut districts: BTreeMap<&str, Vec<&Parcel>> = BTreeMap::new();
    for parcel in graph.list_parcels() {
        districts
            .entry(&parcel.zoning_district_id)
            .or_default()
            .push(parcel);
    }
    districts
}

/// The outlines of all land in these parcels.
fn district_outlines(
    graph: &CadastralGraph,
    parcels: &[&Parcel],
) -> Result<Vec<Outline>, P2AError> {
    let mut land: Vec<PolygonRing> = Vec::new();
    for parcel in parcels {
        let ring = graph.parcel_polygon(&parcel.id)?;
        // One at a time, as the game does, because corners are rounded each time.
        land = if land.is_empty() {
            vec![ring]
        } else {
            combine_polygons(PolygonOperation::Union, &land, &[ring])?
        };
    }
    let mut outlines: Vec<_> = land.into_iter().map(outline).collect();
    outlines.sort_unstable();
    Ok(outlines)
}

/// Pairs parcels with the same outline: from the made one to the current one.
fn kept_parcels<'a>(
    current: &HashMap<&'a str, Outline>,
    made: &HashMap<&'a str, Outline>,
) -> HashMap<&'a str, &'a str> {
    let by_outline = |outlines: &HashMap<&'a str, Outline>| {
        let mut groups: BTreeMap<Outline, BTreeSet<&'a str>> = BTreeMap::new();
        for (&id, outline) in outlines {
            groups.entry(outline.clone()).or_default().insert(id);
        }
        groups
    };
    let current = by_outline(current);
    by_outline(made)
        .iter()
        .filter_map(|(outline, made)| {
            Some(
                made.iter()
                    .copied()
                    .zip(current.get(outline)?.iter().copied()),
            )
        })
        .flatten()
        .collect()
}

/// The identifier that each made parcel gets. A retired one is never used again.
fn name_parcels(
    current: &CadastralGraph,
    made: &CadastralGraph,
    kept: &HashMap<&str, &str>,
    tick: u64,
) -> HashMap<String, String> {
    let mut used: HashSet<String> = current
        .list_parcels()
        .iter()
        .map(|parcel| &parcel.id)
        .chain(current.list_lineage().iter().flat_map(|event| {
            let sources = event.source_parcel_ids.iter();
            sources.chain(&event.resulting_parcel_ids)
        }))
        .cloned()
        .collect();
    let mut names: HashMap<String, String> = kept
        .iter()
        .map(|(&made, &current)| (made.to_owned(), current.to_owned()))
        .collect();
    let mut added: Vec<&Parcel> = made
        .list_parcels()
        .iter()
        .filter(|parcel| !kept.contains_key(parcel.id.as_str()))
        .collect();
    added.sort_by_cached_key(|parcel| id_key(&parcel.id));
    let mut number = 1;
    for parcel in added {
        let mut name = parcel.id.clone();
        while used.contains(&name) {
            name = format!("legacy-parcel:{tick}:{number}:{}", parcel.id);
            number += 1;
        }
        used.insert(name.clone());
        names.insert(parcel.id.clone(), name);
    }
    names
}

fn rename(made: &mut CadastralSnapshot, names: &HashMap<String, String>, current: &CadastralGraph) {
    for parcel in &mut made.parcels {
        parcel.id.clone_from(&names[&parcel.id]);
        if let Some(kept) = current.get_parcel(&parcel.id) {
            parcel
                .historical_parent_ids
                .clone_from(&kept.historical_parent_ids);
            parcel.owner_id.clone_from(&kept.owner_id);
        }
    }
    for edge in &mut made.edges {
        let sides = [&mut edge.left_parcel_id, &mut edge.right_parcel_id];
        for id in sides.into_iter().flatten() {
            id.clone_from(&names[id]);
        }
    }
    for block in &mut made.blocks {
        block.parcel_ids = sorted(block.parcel_ids.iter().map(|id| &names[id]));
    }
}

fn next_event_id(lineage: &[ParcelLineageEvent]) -> String {
    let used: HashSet<&str> = lineage.iter().map(|event| event.id.as_str()).collect();
    (lineage.len() + 1..)
        .map(|number| format!("legacy-boundary-adjustment:{number}"))
        .find(|id| !used.contains(id.as_str()))
        .expect("there are more numbers than events")
}

fn sorted<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<_> = ids.cloned().collect();
    ids.sort_unstable();
    ids
}

fn outline(ring: PolygonRing) -> Outline {
    let forward: Outline = without_straight_points(ring)
        .into_iter()
        .map(|point| (coordinate(point.x), coordinate(point.y)))
        .collect();
    let mut backward = forward.clone();

    backward.reverse();
    least_rotation(&forward).min(least_rotation(&backward))
}

/// Linear minimal cyclic rotation. If two candidate prefixes tie until
/// offset k, their next differing key excludes k+1 starts on the larger side.
/// Only the winning rotation is copied, rather than allocating every candidate.
fn least_rotation(ring: &[(u64, u64)]) -> Outline {
    let n = ring.len();
    if n == 0 {
        return Vec::new();
    }
    let (mut i, mut j, mut k) = (0, 1, 0);
    while i < n && j < n && k < n {
        match ring[(i + k) % n].cmp(&ring[(j + k) % n]) {
            std::cmp::Ordering::Equal => k += 1,
            std::cmp::Ordering::Greater => {
                i += k + 1;
                if i <= j {
                    i = j + 1;
                }
                k = 0;
            }
            std::cmp::Ordering::Less => {
                j += k + 1;
                if j <= i {
                    j = i + 1;
                }
                k = 0;
            }
        }
    }
    let start = i.min(j);
    [&ring[start..], &ring[..start]].concat()
}

/// To a millionth of a meter. Adding zero turns -0 into 0.
fn coordinate(value: f64) -> u64 {
    (round(value * 1_000_000.0) / 1_000_000.0 + 0.0).to_bits()
}

fn without_straight_points(mut ring: PolygonRing) -> PolygonRing {
    while ring.len() > 3 {
        let count = ring.len();
        let corners: PolygonRing = (0..count)
            .filter(|&index| {
                let before = ring[(index + count - 1) % count];
                !is_redundant(before, ring[index], ring[(index + 1) % count])
            })
            .map(|index| ring[index])
            .collect();
        if corners.len() == count || corners.len() < 3 {
            break;
        }
        ring = corners;
    }
    ring
}

fn is_redundant(before: WorldPoint, point: WorldPoint, after: WorldPoint) -> bool {
    let cross =
        (point.x - before.x) * (after.y - point.y) - (point.y - before.y) * (after.x - point.x);
    let dot =
        (point.x - before.x) * (point.x - after.x) + (point.y - before.y) * (point.y - after.y);
    cross.abs() <= 1e-7 && dot <= 1e-7
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cadastre::generation::{ZonedCell, generate_parcels};

    /// Homes in a row of three cells, with a road along part of it.
    fn row(zoned: &[i32], roads: &[i32]) -> CadastralSnapshot {
        let zones: Vec<_> = zoned
            .iter()
            .map(|&x| ZonedCell {
                x,
                y: 1,
                zone: "residential".into(),
            })
            .collect();
        let roads = roads.iter().map(|&x| (x, 0)).collect();
        generate_parcels(&zones, &roads, |_| true).unwrap()
    }

    fn city(zoned: &[i32], roads: &[i32]) -> CadastralGraph {
        CadastralGraph::try_from_snapshot(row(zoned, roads)).unwrap()
    }

    fn ids(graph: &CadastralGraph) -> Vec<&str> {
        graph
            .list_parcels()
            .iter()
            .map(|parcel| parcel.id.as_str())
            .collect()
    }

    #[test]
    fn outlines_ignore_start_direction_and_straight_points() {
        let ring = |points: &[(f64, f64)]| {
            outline(points.iter().map(|&(x, y)| WorldPoint { x, y }).collect())
        };
        let square = ring(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]);
        assert_eq!(
            square,
            ring(&[
                (20.0, 20.0),
                (20.0, 0.0),
                (10.0, 0.0),
                (-0.0, 0.0),
                (0.0, 20.0)
            ])
        );
        assert_ne!(square, ring(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)]));
    }

    fn slow_rotation(ring: &[(u64, u64)]) -> Outline {
        (0..ring.len())
            .map(|start| [&ring[start..], &ring[..start]].concat())
            .min()
            .unwrap_or_default()
    }

    #[test]
    fn minimum_rotation_matches_the_reference_even_with_repeated_keys() {
        // Exhaust every ternary sequence through length eight, including ties
        // in the lowest key, repeated cycles, and empty input.
        for len in 0..=8 {
            for mut number in 0..3usize.pow(len) {
                let ring: Outline = (0..len)
                    .map(|_| {
                        let digit = number % 3;
                        number /= 3;
                        [(0, 1), (0, 2), (u64::MAX, 0)][digit]
                    })
                    .collect();
                assert_eq!(least_rotation(&ring), slow_rotation(&ring), "{ring:?}");
            }
        }
    }

    #[test]
    fn large_and_reversed_outlines_match_original_canonical_order() {
        // Many equal keys and a long low prefix exercise the skip logic.
        for ring in [
            (0..2048)
                .map(|i| ((i / 31) % 5, i % 7))
                .collect::<Outline>(),
            (0..2048)
                .map(|i| (u64::from(i == 1700), 0))
                .collect::<Outline>(),
            vec![(0, u64::MAX); 2048],
        ] {
            let reversed: Outline = ring.iter().rev().copied().collect();
            assert_eq!(
                least_rotation(&ring).min(least_rotation(&reversed)),
                slow_rotation(&ring).min(slow_rotation(&reversed))
            );
        }
    }

    #[test]
    fn signed_coordinate_outline_matches_old_orientation_choice() {
        let ring: PolygonRing = [
            (-30.0, -20.0),
            (-15.0, -20.0),
            (-0.0, -20.0),
            (0.0, 2.0),
            (-30.0, 2.0),
        ]
        .into_iter()
        .map(|(x, y)| WorldPoint { x, y })
        .collect();
        let forward: Outline = without_straight_points(ring.clone())
            .into_iter()
            .map(|point| (coordinate(point.x), coordinate(point.y)))
            .collect();
        let backward: Outline = forward.iter().rev().copied().collect();
        let wanted = slow_rotation(&forward).min(slow_rotation(&backward));
        assert_eq!(outline(ring.clone()), wanted);
        let mut rotated = ring;
        rotated.rotate_left(3);
        rotated.reverse();
        assert_eq!(outline(rotated), wanted);
    }

    #[test]
    #[ignore = "manual release benchmark; wall-clock time is not a test invariant"]
    fn benchmark_outline_rotation() {
        use std::{hint::black_box, time::Instant};
        let ring: Outline = (0..4096).map(|i| ((i / 37) % 11, i % 13)).collect();
        let reverse: Outline = ring.iter().rev().copied().collect();
        let slow = || slow_rotation(black_box(&ring)).min(slow_rotation(black_box(&reverse)));
        let fast = || least_rotation(black_box(&ring)).min(least_rotation(black_box(&reverse)));
        assert_eq!(slow(), fast());
        let mut before = Vec::new();
        let mut after = Vec::new();
        for _ in 0..9 {
            let start = Instant::now();
            black_box(slow());
            before.push(start.elapsed());
            let start = Instant::now();
            black_box(fast());
            after.push(start.elapsed());
        }
        before.sort_unstable();
        after.sort_unstable();
        println!(
            "URB01_ROTATION_BENCH vertices={} samples=9 reference_ns={} optimized_ns={}",
            ring.len(),
            before[4].as_nanos(),
            after[4].as_nanos()
        );
    }

    #[test]
    fn district_index_preserves_original_parcel_order() {
        let zones: Vec<_> = (0..12)
            .map(|x| ZonedCell {
                x,
                y: 1,
                zone: if x % 4 < 2 {
                    "residential"
                } else {
                    "commercial"
                }
                .into(),
            })
            .collect();
        let roads = (0..12).map(|x| (x, 0)).collect();
        let snapshot = generate_parcels(&zones, &roads, |_| true).unwrap();
        let graph = CadastralGraph::try_from_snapshot(snapshot.clone()).unwrap();
        let indexed = district_parcels(&graph);
        assert_eq!(
            indexed.keys().copied().collect::<Vec<_>>(),
            ["commercial", "residential"]
        );
        for (district, parcels) in indexed {
            let original: Vec<_> = graph
                .list_parcels()
                .iter()
                .filter(|p| p.zoning_district_id == district)
                .collect();
            assert_eq!(parcels, original);
        }
        assert_eq!(resurvey(&graph, snapshot, &BTreeSet::new(), 7), Ok(None));
    }

    #[test]
    fn unchanged_parcels_stay_and_others_are_replaced() {
        let before = city(&[0, 2], &[0, 1, 2]);
        assert_eq!(ids(&before), ["parcel:0,1", "parcel:2,1"]);
        let none = BTreeSet::new();
        assert_eq!(
            resurvey(&before, row(&[0, 2], &[0, 1, 2]), &none, 5),
            Ok(None)
        );

        // Two cells on the left are now one parcel, whose name was in use.
        let wider = row(&[0, 1, 3], &[0, 1, 2, 3]);
        let after = resurvey(&before, wider.clone(), &none, 5).unwrap().unwrap();
        assert_eq!(ids(&after), ["legacy-parcel:5:1:parcel:0,1", "parcel:3,1"]);
        let [event] = after.list_lineage() else {
            panic!("one event expected");
        };
        assert_eq!(event.id, "legacy-boundary-adjustment:1");
        assert_eq!(event.source_parcel_ids, ["parcel:0,1", "parcel:2,1"]);

        let protected = BTreeSet::from(["parcel:2,1".to_owned()]);
        assert_eq!(
            resurvey(&before, wider, &protected, 5),
            Err(SurveyRefusal::ProtectedParcel)
        );
        let kept = resurvey(&before, row(&[2], &[0, 1, 2]), &protected, 5);
        assert_eq!(ids(&kept.unwrap().unwrap()), ["parcel:2,1"]);
    }

    #[test]
    fn retired_parcel_ids_and_lineage_survive_an_empty_survey() {
        let before = city(&[0], &[0]);
        let protected = BTreeSet::new();
        let empty = resurvey(&before, row(&[], &[0]), &protected, 40)
            .unwrap()
            .unwrap();
        assert!(empty.list_parcels().is_empty());
        assert_eq!(empty.list_lineage().len(), 1);
        let empty = CadastralGraph::try_from_snapshot(empty.snapshot()).unwrap();
        assert!(
            resurvey(&empty, row(&[], &[0]), &protected, 40)
                .unwrap()
                .is_none()
        );
        let next = resurvey(&empty, row(&[0], &[0]), &protected, 41)
            .unwrap()
            .unwrap();
        assert_eq!(next.list_lineage().len(), 2);
        assert_eq!(next.list_lineage()[0], empty.list_lineage()[0]);
        assert_ne!(ids(&next), ids(&before));
        assert!(next.list_lineage()[1].source_parcel_ids.is_empty());
        assert_eq!(next.list_lineage()[1].resulting_parcel_ids, ids(&next));
    }

    /// As `is_same_land`, but with all parcels.
    fn has_same_outlines(a: &CadastralGraph, b: &CadastralGraph) -> bool {
        let [a, b] = [a, b].map(|graph| {
            let districts = district_parcels(graph).into_iter();
            let outlines = |parcels: Vec<_>| district_outlines(graph, &parcels).unwrap();
            let districts = districts.map(|(name, it)| (name.to_owned(), outlines(it)));
            districts.collect::<BTreeMap<_, _>>()
        });
        a == b
    }

    #[test]
    fn only_parcels_that_differ_decide_whether_the_land_is_the_same() {
        // Homes and shops in blocks of 3 cells, with a street around each.
        let survey = |number: u64, side: i32| {
            let is_street = |at: i32| at % 4 == 0;
            let cells = (0..side * side).map(|cell| (cell % side, cell / side));
            let (streets, land): (Vec<_>, Vec<_>) =
                cells.partition(|&(x, y)| is_street(x) || is_street(y));
            let zoned = land.into_iter().enumerate().filter_map(|(index, (x, y))| {
                let kind = number.wrapping_mul(index as u64 * 2 + 7) >> 9 & 7;
                let zone = match kind {
                    0 => return None,
                    1..=3 => "commercial",
                    _ => "residential",
                };
                let zone = zone.into();
                Some(ZonedCell { x, y, zone })
            });
            let zoned: Vec<_> = zoned.collect();
            generate_parcels(&zoned, &streets.into_iter().collect(), |_| true).unwrap()
        };
        let load = |it| CadastralGraph::try_from_snapshot(it).unwrap();
        let compare = |a: &CadastralGraph, b: &CadastralGraph| {
            let [first, second] = [a, b].map(|it| outlines(it).unwrap());
            let is_same = is_same_land(a, &first, b, &second).unwrap();
            assert_eq!(is_same, has_same_outlines(a, b));
            is_same
        };
        let mut splits = 0;
        for number in 1..25 {
            let made = load(survey(number * 2_654_435_761, 13));
            assert!(compare(&made, &made));
            let other = load(survey(number * 2_654_435_761 + 512, 13));
            assert!(!compare(&made, &other));
            // Somebody divides some of the parcels.
            let mut divided = load(made.snapshot());
            for parcel in made.list_parcels().iter().step_by(3) {
                let ring = made.parcel_polygon(&parcel.id).unwrap();
                let corners = 0..ring.len();
                let mut cuts =
                    corners.map(|at| [ring[at], ring[(at + ring.len() / 2) % ring.len()]]);
                let is_split = cuts.any(|cut| divided.split_parcel(&parcel.id, &cut).committed);
                splits += u32::from(is_split);
            }
            assert!(compare(&divided, &made));
            assert!(!compare(&divided, &other));
        }
        assert!(splits > 100, "{splits}");
    }
}
