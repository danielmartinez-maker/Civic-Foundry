//! What everyone in the city has in the bank, and what they owe it.

/// What some customers of the banks have and owe, in cents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Customers {
    pub deposits: i64,
    pub loans: i64,
}

/// The books of all banks together. The city has its own accounts elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Banks {
    pub firms: Customers,
    /// Everyone who owns land or buildings, and developers.
    pub owners: Customers,
    /// Those who bought a home. What they have is with the households.
    pub home_buyers: Customers,
    pub households: Customers,
}

impl Banks {
    pub fn all(&self) -> [Customers; 4] {
        [self.firms, self.owners, self.home_buyers, self.households]
    }

    pub fn total(&self) -> Customers {
        self.all()
            .into_iter()
            .fold(Customers::default(), |sum, it| Customers {
                deposits: sum.deposits + it.deposits,
                loans: sum.loans + it.loans,
            })
    }

    /// What banks lent beyond what people in the city brought them. It comes from outside the
    /// city. Below zero if they have more than they lent, which they keep outside.
    pub fn from_outside(&self) -> i64 {
        let total = self.total();
        total.loans - total.deposits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_lent_and_was_not_brought_comes_from_outside() {
        let of = |deposits, loans| Customers { deposits, loans };
        let banks = Banks {
            firms: of(10, 300),
            owners: of(50, 0),
            home_buyers: of(0, 400),
            households: of(500, 20),
        };
        assert_eq!(banks.total(), of(560, 720));
        assert_eq!(banks.from_outside(), 160);
        assert_eq!(Banks::default().from_outside(), 0);
    }
}
