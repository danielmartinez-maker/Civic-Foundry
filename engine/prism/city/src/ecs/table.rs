//! All entities of a kind.

/// Declares the table of a kind, and the row that has all that is known about one entity.
///
/// ```ignore
/// table! {
///     /// Trees along streets.
///     pub struct Trees of Tree, with rows TreeRow {
///         /// In years.
///         age: f64,
///     }
/// }
/// ```
///
/// A slot keeps its old values in the columns after its entity is gone. So who goes through a
/// column must go through `entries`, or not mind.
#[cfg_attr(
    not(test),
    expect(unused_macros, reason = "KRN-16 has the first table")
)]
macro_rules! table {
    (
        $(#[$about:meta])*
        $see:vis struct $table:ident of $kind:ty, with rows $row:ident {
            $($(#[$note:meta])* $column:ident: $type:ty,)+
        }
    ) => {
        /// All that is known about one entity.
        #[derive(Clone, Debug, PartialEq)]
        $see struct $row {
            $($(#[$note])* pub $column: $type,)+
        }

        $(#[$about])*
        #[derive(Clone, Debug, Default)]
        $see struct $table {
            identities: $crate::kernel::Store<$kind, ()>,
            /// Which slots got or lost an entity.
            lives: $crate::ecs::Changes,
            $($(#[$note])* pub $column: $crate::ecs::Column<$type>,)+
        }

        #[allow(dead_code)]
        impl $table {
            $see fn insert(&mut self, row: $row) -> $crate::kernel::Id<$kind> {
                let id = self.identities.insert(());
                let entry = id.index() as usize;
                $(self.$column.put(entry, row.$column);)+
                self.lives.note(entry, self.identities.slots());
                id
            }

            /// Its ID names nothing from now on.
            $see fn remove(&mut self, id: $crate::kernel::Id<$kind>) -> Option<$row> {
                self.identities.remove(id)?;
                let entry = id.index() as usize;
                self.lives.note(entry, self.identities.slots());
                Some($row { $($column: self.$column[entry].clone(),)+ })
            }

            /// Where the entity is in all columns, if it is still there.
            $see fn entry(&self, id: $crate::kernel::Id<$kind>) -> Option<usize> {
                self.identities.get(id)?;
                Some(id.index() as usize)
            }

            /// Which entity is there now, if there is one.
            $see fn id_at(&self, entry: usize) -> Option<$crate::kernel::Id<$kind>> {
                self.identities.id_at(entry)
            }

            /// All entities, and where they are in the columns, in that order.
            $see fn entries(
                &self,
            ) -> impl Iterator<Item = (usize, $crate::kernel::Id<$kind>)> {
                self.identities.iter().map(|(id, _)| (id.index() as usize, id))
            }

            /// How many slots there are, also those without an entity.
            $see fn slots(&self) -> usize {
                self.identities.slots()
            }

            /// Which slots got or lost an entity.
            $see fn lives(&self) -> &$crate::ecs::Changes {
                &self.lives
            }

            /// The generations of all slots, and the free ones, for a save.
            $see fn identity_state(&self) -> (&[u32], &[u32]) {
                self.identities.identity_state()
            }

            /// The table with this `identity_state` and these entities. `None` if they
            /// contradict each other. `vacant` fills slots without an entity.
            $see fn restore(
                generations: Vec<u32>,
                free: Vec<u32>,
                entities: Vec<($crate::kernel::Id<$kind>, $row)>,
                vacant: &$row,
            ) -> Option<Self> {
                let ids = entities.iter().map(|it| (it.0, ()));
                let identities = $crate::kernel::Store::restore(generations, free, ids)?;
                let mut rows = vec![None; identities.slots()];
                for (id, row) in entities {
                    rows[id.index() as usize] = Some(row);
                }
                let mut table = Self { identities, ..Self::default() };
                for (entry, row) in rows.into_iter().enumerate() {
                    let row = row.unwrap_or_else(|| vacant.clone());
                    $(table.$column.put(entry, row.$column);)+
                }
                Some(table)
            }
        }
    };
}

#[cfg_attr(
    not(test),
    expect(unused_imports, reason = "KRN-16 has the first table")
)]
#[cfg(test)]
pub(super) mod tests {
    #[derive(Clone, Debug, PartialEq)]
    pub struct Animal;

    table! {
        /// For tests.
        pub struct Animals of Animal, with rows AnimalRow {
            /// Where it is.
            place: Option<u32>,
            name: String,
        }
    }

    pub fn animal(name: &str, place: Option<u32>) -> AnimalRow {
        let name = name.to_owned();
        AnimalRow { place, name }
    }

    #[test]
    fn a_removed_entity_names_nothing() {
        let mut animals = Animals::default();
        let cat = animals.insert(animal("cat", Some(3)));
        let dog = animals.insert(animal("dog", None));
        assert_eq!(animals.remove(cat), Some(animal("cat", Some(3))));
        assert_eq!((animals.entry(cat), animals.remove(cat)), (None, None));
        assert_eq!(animals.id_at(0), None);
        assert!(animals.entries().eq([(1, dog)]));
        assert_eq!(animals.name[animals.entry(dog).unwrap()], "dog");
    }

    #[test]
    fn a_slot_used_again_is_another_entity() {
        let mut animals = Animals::default();
        let cat = animals.insert(animal("cat", Some(3)));
        animals.remove(cat);
        let owl = animals.insert(animal("owl", None));
        assert_eq!((animals.entry(cat), animals.entry(owl)), (None, Some(0)));
        assert_eq!((animals.slots(), animals.id_at(0)), (1, Some(owl)));
        assert_eq!((&*animals.name[0], animals.place[0]), ("owl", None));
    }

    #[test]
    fn identities_survive_saving() {
        let mut animals = Animals::default();
        let ids = ["a", "b", "c", "d"].map(|it| animals.insert(animal(it, Some(1))));
        animals.remove(ids[2]);
        animals.remove(ids[0]);
        let (generations, free) = animals.identity_state();
        let (generations, free) = (generations.to_vec(), free.to_vec());
        let rows: Vec<_> = {
            let row = |(at, id): (usize, _)| (id, animal(&animals.name[at], animals.place[at]));
            animals.entries().map(row).collect()
        };
        let vacant = animal("", None);
        let mut again =
            Animals::restore(generations.clone(), free.clone(), rows.clone(), &vacant).unwrap();
        assert!(again.entries().eq(animals.entries()));
        assert_eq!(again.entry(ids[0]), None);
        assert_eq!(again.name.iter().collect::<Vec<_>>(), ["", "b", "", "d"]);
        let next = [&mut animals, &mut again].map(|it| it.insert(animal("e", None)));
        assert_eq!(next[0], next[1]);

        let twice = [rows.clone(), rows.clone()].concat();
        assert!(Animals::restore(generations.clone(), free, twice, &vacant).is_none());
        assert!(Animals::restore(generations, Vec::new(), rows, &vacant).is_none());
    }
}
