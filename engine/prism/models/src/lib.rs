//! The models of buildings, plants and vehicles as triangles for a graphics card.
//!
//! They are made while the game runs, as that takes about a millisecond for each.

mod mesh;

use std::collections::HashMap;

use prism_art::job::{self, Model};
use prism_game::scene::art::{Catalog, Picture, Sheet};

pub use mesh::{LEVELS, Mesh, SPAN, Vertex};

/// All models, by the pictures that the flat map has of them.
pub struct Shelf {
    models: Vec<Model>,
    /// By sheet and the first picture of a model.
    by_picture: HashMap<(&'static str, usize), usize>,
}

/// A model from some side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// Its number on the shelf.
    pub model: usize,
    /// How much of a whole turn clockwise it was turned for the picture.
    pub turn: f32,
}

impl Shelf {
    pub fn new(catalog: &Catalog) -> Self {
        let models = job::models(catalog);
        let numbered = models.iter().enumerate();
        let by_picture = numbered.map(|(at, it)| ((it.picture.sheet.name(), it.picture.slot), at));
        Self {
            by_picture: by_picture.collect(),
            models,
        }
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    /// `None` for what is no model, such as the ground.
    pub fn find(&self, picture: Picture) -> Option<Found> {
        // The first of the pictures around a model is the last one with a name on the shelf.
        for side in 0..=picture.slot.min(MOST_SIDES - 1) {
            let first = (picture.sheet.name(), picture.slot - side);
            if let Some(&model) = self.by_picture.get(&first) {
                let sides = self.models[model].sides;
                return (side < sides).then_some(Found {
                    model,
                    turn: side as f32 / sides as f32,
                });
            }
        }
        None
    }

    pub fn name(&self, model: usize) -> &str {
        &self.models[model].name
    }

    pub fn is_plant(&self, model: usize) -> bool {
        self.models[model].picture.sheet == Sheet::Flora
    }

    /// Whether it grows out of the ground, unlike a bench or a playground.
    pub fn grows(&self, model: usize) -> bool {
        let name = self.name(model);
        self.is_plant(model) && (name.starts_with("tree") || name.starts_with("shrub"))
    }

    pub fn mesh(&self, model: usize) -> Mesh {
        Mesh::of(&self.models[model].build(), self.is_plant(model))
    }
}

/// No model has pictures from more sides.
const MOST_SIDES: usize = 32;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_find_their_models_and_sides() {
        let catalog = Catalog::rich();
        let shelf = Shelf::new(&catalog);
        assert_eq!(shelf.len(), 701);
        for (at, model) in shelf.models.iter().enumerate() {
            assert!(model.sides <= MOST_SIDES);
            for side in 0..model.sides {
                let slot = model.picture.slot + side;
                let picture = Picture {
                    slot,
                    ..model.picture
                };
                let turn = side as f32 / model.sides as f32;
                assert_eq!(shelf.find(picture), Some(Found { model: at, turn }));
            }
        }
        let grass = Picture {
            sheet: Sheet::Ground,
            slot: 3,
        };
        assert_eq!(shelf.find(grass), None);
    }

    #[test]
    fn simpler_versions_keep_the_size_of_their_model() {
        let shelf = Shelf::new(&Catalog::rich());
        for at in 0..shelf.len() {
            let (name, mesh) = (shelf.name(at), shelf.mesh(at));
            let whole = mesh.bounds(0).expect("the first version has triangles");
            assert!(whole.iter().all(|(low, high)| low < high), "{name} is flat");
            for level in 1..LEVELS {
                let bounds = mesh.bounds(level).expect("simpler ones too");
                for (axis, (now, before)) in bounds.into_iter().zip(whole).enumerate() {
                    let off = f32::max((now.0 - before.0).abs(), (now.1 - before.1).abs());
                    assert!(off <= 0.002, "{name} {level} {axis}: {now:?} {before:?}");
                }
            }
        }
    }

    #[test]
    fn simpler_versions_have_fewer_triangles() {
        let shelf = Shelf::new(&Catalog::rich());
        let mut sums = [0; LEVELS];
        for at in 0..shelf.len() {
            let counts = shelf.mesh(at).levels.map(|it| it.len() / 3);
            let has_fewer = counts.is_sorted_by(|a, b| a >= b);
            assert!(has_fewer, "{} {counts:?}", shelf.name(at));
            sums.iter_mut().zip(counts).for_each(|(sum, it)| *sum += it);
        }
        println!("triangles by version: {sums:?}");
        assert!(sums[1] * 2 < sums[0] && sums[3] * 12 < sums[0], "{sums:?}");
    }
}
