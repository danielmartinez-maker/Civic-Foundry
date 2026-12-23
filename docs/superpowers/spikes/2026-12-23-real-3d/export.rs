//! Throwaway: writes models and a map for the speed test.
use crate::color::{Finish, linear};
use crate::job::{self, Model};
use crate::scene::{Dye, MAIN, SECOND, Skin, Spot, THIRD};
use prism_game::scene::art::{Catalog, Sheet};
use prism_world::world::World;
use std::collections::HashMap;

const SPAN: f64 = 4.0;
struct Vert { at: [f64; 3], normal: [f64; 3], color: [f64; 3], finish: u8, dye: u8 }

fn kind(sheet: Sheet) -> Option<u32> {
    Some(match sheet {
        Sheet::Homes | Sheet::MoreHomes => 0,
        Sheet::Shops | Sheet::MoreShops => 1,
        Sheet::Midrise | Sheet::MoreMidrise => 2,
        Sheet::Towers | Sheet::Offices | Sheet::MoreTowers | Sheet::MoreOffices => 3,
        Sheet::Factories | Sheet::Workshops | Sheet::MoreFactories | Sheet::MoreWorkshops => 4,
        Sheet::Flora => 5,
        Sheet::Traffic => 6,
        _ => return None,
    })
}

fn mesh(model: &Model, least: f64, grid: f64) -> (Vec<Vert>, Vec<u32>) {
    let scene = model.build();
    let (mut verts, mut index) = (Vec::new(), Vec::new());
    for part in &scene.parts {
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for c in &part.corners { for (k, v) in [c.0, c.1, c.2].into_iter().enumerate() { low[k] = low[k].min(v); high[k] = high[k].max(v); } }
        let mut size = [0, 1, 2].map(|k| high[k] - low[k]);
        size.sort_by(f64::total_cmp);
        let leaves = matches!(part.skin, Skin::Leaves(_));
        if !leaves && size[2] < least { continue; }
        let grid = if part.is_smooth || leaves { grid } else { 0.0 };
        let snap = |c: Spot| if grid > 0.0 { Spot((c.0 / grid).round() * grid, (c.1 / grid).round() * grid, (c.2 / grid).round() * grid) } else { c };
        let corners: Vec<Spot> = part.corners.iter().map(|&c| snap(c)).collect();
        let normal_of = |face: &[usize]| {
            let mut n = Spot(0.0, 0.0, 0.0);
            for k in 1..face.len() - 1 { n = n + (corners[face[k]] - corners[face[0]]).cross(corners[face[k + 1]] - corners[face[0]]); }
            n
        };
        let mut smooth = vec![Spot(0.0, 0.0, 0.0); corners.len()];
        for face in &part.faces { let n = normal_of(face); for &c in face { smooth[c] = smooth[c] + n; } }
        let (color, finish, dye) = match &part.skin {
            Skin::Plain(p) => {
                let l = linear(p.color);
                match scene.dye_of(p.color) {
                    Some(d) if format!("{:?}", model.picture.sheet).starts_with("More") || model.picture.sheet == Sheet::Traffic => {
                        let base = linear(match d { Dye::Main => MAIN, Dye::Second => SECOND, Dye::Third => THIRD });
                        let light = l.iter().sum::<f64>() / base.iter().sum::<f64>();
                        ([light.min(1.0); 3], p.finish, match d { Dye::Main => 1, Dye::Second => 2, Dye::Third => 3 })
                    }
                    _ => (l, p.finish, 0),
                }
            }
            Skin::Leaves(_) => ([0.1, 0.2, 0.05], Finish::Matte, 0),
            Skin::Lawn(_) => (linear(0x7a_9a4c), Finish::Matte, 0),
        };
        let finish = match finish { Finish::Matte => 0, Finish::Satin => 1, Finish::Metal => 2, Finish::Glass => 3, Finish::Water => 4, Finish::Siding => 5, Finish::Brick => 6, Finish::Glow => 7 };
        let finish = if leaves { 8 } else if matches!(part.skin, Skin::Lawn(_)) { 9 } else { finish };
        for face in &part.faces {
            let n = normal_of(face);
            if n.length() < 1e-9 { continue; }
            let n = n.unit();
            if n.2 < -0.95 && face.iter().all(|&c| corners[c].2 < 0.02) { continue; }
            let first = verts.len() as u32;
            for &c in face {
                let n = if part.is_smooth || leaves { smooth[c].unit() } else { n };
                let color = if let Skin::Leaves(l) = &part.skin { l[c] } else { color };
                let p = corners[c];
                verts.push(Vert { at: [p.0, p.1, p.2], normal: [n.0, n.1, n.2], color, finish, dye });
            }
            for k in 1..face.len() as u32 - 1 {
                let (a, b, c) = (corners[face[0]], corners[face[k as usize]], corners[face[k as usize + 1]]);
                if (b - a).cross(c - a).length() > 1e-10 { index.extend([first, first + k, first + k + 1]); }
            }
        }
    }
    (verts, index)
}

pub fn export() {
    let mut count: HashMap<u32, usize> = HashMap::new();
    let all = job::models(&Catalog::rich());
    let mut by: HashMap<u32, Vec<&Model>> = HashMap::new();
    for m in &all { if let Some(k) = kind(m.picture.sheet) { if k != 5 || (m.name.starts_with("tree_") && is_green(m)) { by.entry(k).or_default().push(m); } } }
    eprintln!("flora {:?}", all.iter().filter(|m| m.picture.sheet == Sheet::Flora).map(|m| m.name.clone()).collect::<std::collections::BTreeSet<_>>());
    let (mut table, mut vb, mut ib) = (Vec::<u8>::new(), Vec::<u8>::new(), Vec::<u8>::new());
    let (mut n_models, mut n_verts, mut n_index) = (0u32, 0u32, 0u32);
    for k in 0..7u32 {
        let list = &by[&k];
        let want = [9, 5, 8, 8, 6, 9, 5][k as usize];
        for i in 0..want.min(list.len()) {
            let m = list[i * list.len() / want.min(list.len())];
            *count.entry(k).or_default() += 1;
            let steps: [(f64, f64); 4] = if k == 5 { [(0.0, 0.0), (0.02, 0.05), (0.05, 0.11), (0.1, 0.2)] } else { [(0.0, 0.0), (0.05, 0.03), (0.11, 0.06), (0.3, 0.15)] };
            let mut head = Vec::<u8>::new();
            let (mut radius, mut top) = (0f64, 0f64);
            let mut told = vec![];
            for (least, grid) in steps {
                let (v, ix) = mesh(m, least, grid);
                let (mut seen, mut place): (HashMap<[u8; 16], u32>, Vec<u32>) = Default::default();
                for v in &v {
                    radius = radius.max((v.at[0].powi(2) + v.at[1].powi(2)).sqrt()); top = top.max(v.at[2]);
                    let mut b = [0u8; 16];
                    for a in 0..3 { b[a * 2..a * 2 + 2].copy_from_slice(&((v.at[a] / SPAN).clamp(-1.0, 1.0) * 32767.0).round().to_le_i16()); }
                    b[6..8].copy_from_slice(&(v.finish as i16 | (v.dye as i16) << 8).to_le_bytes());
                    for a in 0..3 { b[8 + a] = ((v.normal[a] * 127.0).round() as i8) as u8; b[12 + a] = (v.color[a].clamp(0.0, 1.0).sqrt() * 255.0).round() as u8; }
                    let next = n_verts;
                    let id = *seen.entry(b).or_insert_with(|| { vb.extend(b); next });
                    if id == next { n_verts += 1; }
                    place.push(id);
                }
                head.extend(n_index.to_le_bytes()); head.extend((ix.len() as u32).to_le_bytes());
                n_index += ix.len() as u32;
                for i in &ix { ib.extend(place[*i as usize].to_le_bytes()); }
                told.push(ix.len() / 3);
            }
            eprintln!("{k} {} {told:?} r {radius:.2} top {top:.2}", m.name);
            table.extend(k.to_le_bytes()); table.extend((radius as f32).to_le_bytes()); table.extend((top as f32).to_le_bytes()); table.extend(head);
            n_models += 1;
        }
    }
    let raster = crate::maps::mountain_valley();
    let world = World::import(&raster).ok().unwrap();
    let t = world.terrain();
    let mut out = Vec::new();
    for v in [n_models, n_verts, n_index, raster.width as u32, raster.height as u32] { out.extend(v.to_le_bytes()); }
    out.extend(table); out.extend(vb); out.extend(ib);
    for (e, w) in raster.elevation.iter().zip(&t.surface_water) { out.extend((*e as f32).to_le_bytes()); out.extend((f32::from(*w != 0)).to_le_bytes()); }
    std::fs::write("../view3d/data.bin", &out).unwrap();
    eprintln!("{} MB, {n_verts} verts, {} triangles", out.len() / 1_000_000, n_index / 3);
}
trait Le { fn to_le_i16(self) -> [u8; 2]; }
impl Le for f64 { fn to_le_i16(self) -> [u8; 2] { (self as i16).to_le_bytes() } }

fn is_green(m: &Model) -> bool {
    let (mut sum, mut n) = ([0.0; 3], 0.0);
    for p in &m.build().parts { if let Skin::Leaves(l) = &p.skin { for c in l { for k in 0..3 { sum[k] += c[k]; } n += 1.0; } } }
    n > 0.0 && sum[1] > sum[0] * 1.15 && sum[1] > sum[2] * 1.3
}
