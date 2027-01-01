//! Homes for rent and for sale, and what makes one attractive.

use crate::Invalid;
use std::cmp::Ordering;

use prism_domain::home_prices::{SavedHomePrice, SavedHomePrices};
use prism_domain::households::HouseholdKind;
use prism_domain::js_math::round;
use prism_domain::math::pow;
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use serde::Deserialize;

use crate::building_types::{Definition, Intensity};
use crate::economy::sectors::{Profile, SKILLS};
use crate::ecs::Workers;
use crate::lots::lot_cell;
use crate::public_homes;
use crate::rent_assistance::{Help, aid};

pub use prism_domain::households::{Band, Tenure};
pub use prism_domain::minimum_wage::MinimumWage;

/// Income bands, in the order the game goes through them.
pub const BANDS: [Band; 3] = [Band::Lower, Band::Middle, Band::Upper];
pub const TENURES: [Tenure; 2] = [Tenure::Renter, Tenure::Owner];

/// What people of a band are like.
pub struct BandProfile {
    /// Share of the people who move to the city.
    pub share: f64,
    /// Share of them that would rather rent a home, or own it.
    wants_to_rent: f64,
    pub wants_to_own: f64,
    /// Without a minimum wage. `Incomes` has what people earn.
    pub monthly_income: f64,
    /// Share of the income that a home may cost.
    pub fair_burden: f64,
}

impl BandProfile {
    pub const fn of(band: Band) -> &'static Self {
        match band {
            Band::Lower => &Self {
                share: 0.45,
                wants_to_rent: 0.8,
                wants_to_own: 0.2,
                monthly_income: 1_500.0,
                fair_burden: 0.35,
            },
            Band::Middle => &Self {
                share: 0.4,
                wants_to_rent: 0.5,
                wants_to_own: 0.5,
                monthly_income: 2_600.0,
                fair_burden: 0.32,
            },
            Band::Upper => &Self {
                share: 0.15,
                wants_to_rent: 0.3,
                wants_to_own: 0.7,
                monthly_income: 4_500.0,
                fair_burden: 0.28,
            },
        }
    }

    fn preference(&self, wanted: Tenure, offered: Tenure) -> f64 {
        match offered {
            _ if offered == wanted => 1.0,
            Tenure::Renter => self.wants_to_rent,
            Tenure::Owner => self.wants_to_own,
        }
    }
}

/// A building with homes. Addresses are in the order of the names of the buildings.
#[derive(Clone, Copy, Debug)]
pub struct Address {
    pub cell: usize,
    /// The part of the name that differs, like `3,14`, then zeros.
    letters: [u8; 14],
}

impl Address {
    pub fn new(cell: usize, map_width: usize) -> Self {
        let mut letters = [0; 14];
        let name = format!("{},{}", cell % map_width, cell / map_width);
        letters[..name.len()].copy_from_slice(name.as_bytes());
        Self { cell, letters }
    }

    /// Reads the name of a building.
    pub fn parse(name: &str, grid: &Grid) -> Option<Self> {
        let cell = lot_cell(name.strip_prefix("building:")?, grid)?;
        Some(Self::new(cell, grid.width))
    }

    pub fn building_id(&self) -> String {
        let letters = self.letters.iter().take_while(|&&letter| letter != 0);
        let name: String = letters.map(|&letter| char::from(letter)).collect();
        format!("building:lot:{name}")
    }

    /// The order of texts that go on with `|` after the name. It comes after all
    /// digits, so `1,12` is before `1,1`.
    pub(crate) fn before_bar(&self) -> [u8; 14] {
        self.letters
            .map(|letter| if letter == 0 { b'|' } else { letter })
    }
}

impl PartialEq for Address {
    fn eq(&self, other: &Self) -> bool {
        self.cell == other.cell
    }
}

impl Eq for Address {}

impl PartialOrd for Address {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Address {
    fn cmp(&self, other: &Self) -> Ordering {
        self.letters.cmp(&other.letters)
    }
}

/// The homes of one kind of people in a building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Home {
    pub address: Address,
    pub band: Band,
    pub tenure: Tenure,
}

/// What it is like to live somewhere, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivingQuality {
    pub person_accessibility: f64,
    pub service_quality: f64,
    pub neighborhood_quality: f64,
    pub utility_ratio: f64,
    /// How well schools and medical help reach it, if that is known.
    #[serde(default)]
    pub schools: Option<f64>,
    #[serde(default)]
    pub clinics: Option<f64>,
    /// What parks nearby are worth, and how quiet it is, if that is known.
    #[serde(default)]
    pub parks: Option<f64>,
    #[serde(default)]
    pub quiet: Option<f64>,
}

/// What matters more to a household of some age than to others when it looks for a home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taste {
    None,
    /// Families want good schools, and parks.
    Schools,
    /// Old people want medical help, and quiet.
    Clinics,
    /// Young people who live alone want to be near jobs.
    Jobs,
}

/// In the order of their numbers.
pub const TASTES: [Taste; 4] = [Taste::None, Taste::Schools, Taste::Clinics, Taste::Jobs];

/// How much better or worse a home is that has all or nothing of what somebody wants.
const TASTE: f64 = 0.1;
/// How much of that is for parks or quiet, next to schools or medical help.
const SECOND: f64 = 0.3;

/// How much there is of the first wish together with the second. What is not known does not
/// count.
fn both(first: Option<f64>, second: Option<f64>) -> Option<f64> {
    match (first.map(clamp01), second.map(clamp01)) {
        (Some(first), Some(second)) => Some((1.0 - SECOND) * first + SECOND * second),
        (first, _) => first,
    }
}

impl Taste {
    pub fn of(kind: HouseholdKind) -> Self {
        match kind {
            HouseholdKind::Family | HouseholdKind::SingleParent => Self::Schools,
            HouseholdKind::SeniorCouple | HouseholdKind::SeniorSingle => Self::Clinics,
            HouseholdKind::YoungSingle => Self::Jobs,
            HouseholdKind::Couple | HouseholdKind::Single => Self::None,
        }
    }
}

impl LivingQuality {
    fn is_finite(&self) -> bool {
        self.person_accessibility.is_finite()
            && self.service_quality.is_finite()
            && self.neighborhood_quality.is_finite()
            && self.utility_ratio.is_finite()
            && self.schools.is_none_or(f64::is_finite)
            && self.clinics.is_none_or(f64::is_finite)
            && self.parks.is_none_or(f64::is_finite)
            && self.quiet.is_none_or(f64::is_finite)
    }

    /// How much there is for each taste, from 0 to 1. What is not known is in the middle.
    fn likes(&self) -> [f64; TASTES.len()] {
        TASTES.map(|taste| {
            let known = match taste {
                Taste::None => None,
                Taste::Schools => both(self.schools, self.parks),
                Taste::Clinics => both(self.clinics, self.quiet),
                Taste::Jobs => Some(self.person_accessibility),
            };
            known.map_or(0.5, clamp01)
        })
    }

    /// Without power or water, little else counts.
    fn score(&self) -> f64 {
        const IN_THE_DARK: f64 = 0.3;
        let supplies = clamp01(self.utility_ratio);
        let all = clamp01(
            0.3 * clamp01(self.neighborhood_quality)
                + 0.25 * clamp01(self.service_quality)
                + 0.25 * clamp01(self.person_accessibility)
                + 0.2 * supplies,
        );
        all * (IN_THE_DARK + (1.0 - IN_THE_DARK) * supplies)
    }
}

/// What the market says about a residential building.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub cell: usize,
    pub asking_rent: f64,
    /// The most that the owner may ask for, if the city has a limit.
    #[serde(default)]
    pub most_rent: Option<f64>,
    /// What the city asks for at most in a home of its own, if it is not the usual rent.
    #[serde(default)]
    pub public_rent: Option<f64>,
    #[serde(flatten)]
    pub quality: LivingQuality,
}

/// How much a building has for each tenure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub renter: f64,
    pub owner: f64,
}

impl Room {
    /// The bigger a building, the fewer of its homes are for sale.
    pub fn of(definition: &Definition) -> Self {
        let owner_share = match definition.intensity {
            Intensity::Low => 0.6,
            Intensity::Medium => 0.4,
            Intensity::High => 0.25,
        };
        let capacity = f64::from(definition.resident_capacity);
        // Households are whole, so homes have room for whole people.
        let owner = round(capacity * owner_share);
        Self {
            renter: capacity - owner,
            owner,
        }
    }

    /// In a building of the city, where nobody can buy a home.
    pub fn of_public(definition: &Definition) -> Self {
        Self {
            renter: f64::from(definition.resident_capacity),
            owner: 0.0,
        }
    }

    pub fn of_tenure(&self, tenure: Tenure) -> f64 {
        match tenure {
            Tenure::Renter => self.renter,
            Tenure::Owner => self.owner,
        }
    }
}

/// What people of each band earn in a month if they have work.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Incomes {
    /// How much more those with low incomes earn because of the minimum wage, from 0.
    raise: f64,
    /// What families get each month for each child, in dollars.
    for_child: f64,
    /// Whether only families with low incomes get it.
    only_poor: bool,
    /// How much more work of each skill brings than usual, from the simplest.
    wages: [f64; SKILLS],
}

impl Incomes {
    pub fn with(wage: Option<MinimumWage>) -> Self {
        let raise = match wage {
            None => 0.0,
            Some(MinimumWage::TenPercent) => 0.1,
            Some(MinimumWage::TwentyPercent) => 0.2,
            Some(MinimumWage::ThirtyPercent) => 0.3,
        };
        Self {
            raise,
            ..Self::default()
        }
    }

    pub(crate) fn and_for_each_child(self, dollars: f64, only_poor: bool) -> Self {
        Self {
            for_child: dollars,
            only_poor: only_poor && dollars > 0.0,
            ..self
        }
    }

    /// `wages` is what work costs firms now, by skill, compared to usual.
    pub(crate) fn at_wages(self, wages: [f64; SKILLS]) -> Self {
        Self {
            wages: wages.map(|wage| wage - 1.0),
            ..self
        }
    }

    /// What families of a band get for so many children in a month.
    pub(crate) fn for_children(&self, band: Band, count: f64) -> f64 {
        if self.only_poor && band != Band::Lower {
            return 0.0;
        }
        self.for_child * count
    }

    /// How much more simple work costs than usual. Nobody pays less than the minimum wage.
    fn simple_work(&self) -> f64 {
        if self.raise > 0.0 {
            f64::max(self.raise, self.wages[0])
        } else {
            self.wages[0]
        }
    }

    /// What work brings people of a band, compared to usual.
    pub fn factor(&self, band: Band) -> f64 {
        match band {
            Band::Lower => 1.0 + self.simple_work(),
            Band::Middle => 1.0 + self.wages[1],
            Band::Upper => 1.0 + self.wages[2],
        }
    }

    pub fn of(&self, band: Band) -> f64 {
        BandProfile::of(band).monthly_income * self.factor(band)
    }

    /// What firms pay for a job of a trade, compared to usual. A minimum wage only makes
    /// simple work more expensive.
    pub(crate) fn wage_cost(&self, profile: &Profile) -> f64 {
        let [simple, skilled, learned] = profile.skills;
        1.0 + self.simple_work() * simple + self.wages[1] * skilled + self.wages[2] * learned
    }

    /// The most that a home may cost.
    pub fn fair_cost(&self, band: Band) -> f64 {
        self.of(band) * BandProfile::of(band).fair_burden
    }

    /// Share of the income that a home costs.
    pub fn burden(&self, band: Band, monthly_cost: f64) -> f64 {
        monthly_cost / self.of(band)
    }

    pub fn is_burdened(&self, band: Band, monthly_cost: f64) -> bool {
        self.burden(band, monthly_cost) > BandProfile::of(band).fair_burden
    }

    /// From 1 for a home of up to the fair price to 0 for one of twice that.
    pub fn affordability(&self, band: Band, monthly_cost: f64) -> f64 {
        let fair = BandProfile::of(band).fair_burden;
        clamp01((2.0 * fair - self.burden(band, monthly_cost)) / fair)
    }
}

/// The homes of one tenure in a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub address: Address,
    pub tenure: Tenure,
    /// Residents who fit.
    pub capacity: f64,
    pub monthly_cost: f64,
    /// What the city pays of it for people with low incomes.
    aid: f64,
    quality: f64,
    likes: [f64; TASTES.len()],
    /// What a limit takes off the rent of the market.
    pub held_back: f64,
    /// Whether the city owns the building.
    is_public: bool,
    incomes: Incomes,
}

impl Offer {
    /// The city only lets people with low incomes into its homes.
    pub fn is_open_to(&self, band: Band) -> bool {
        !self.is_public || band == Band::Lower
    }

    /// How well those who can live there can afford it, from 0 to 1.
    pub(crate) fn fairness(&self) -> f64 {
        if self.is_public {
            return self.affordability(Band::Lower);
        }
        clamp01(BANDS.iter().fold(0.0, |sum, &band| {
            sum + BandProfile::of(band).share * self.affordability(band)
        }))
    }

    /// What people of a band pay each month.
    pub fn cost_for(&self, band: Band) -> f64 {
        match band {
            Band::Lower => self.monthly_cost - self.aid,
            Band::Middle | Band::Upper => self.monthly_cost,
        }
    }

    /// Whether it costs people of a band more than a fair share of their income.
    pub(crate) fn burdens(&self, band: Band) -> bool {
        self.incomes.is_burdened(band, self.cost_for(band))
    }

    /// Share of their income that it costs people of a band.
    pub(crate) fn burden(&self, band: Band) -> f64 {
        self.incomes.burden(band, self.cost_for(band))
    }

    /// As `Incomes::affordability`, for people of a band.
    pub fn affordability(&self, band: Band) -> f64 {
        self.incomes.affordability(band, self.cost_for(band))
    }

    /// How much it has of what somebody wants, from 0 to 1.
    pub fn liking(&self, taste: Taste) -> f64 {
        self.likes[taste as usize]
    }

    /// How much people of a band like it, from 0 to 1.
    pub fn score(&self, band: Band, wanted: Tenure, taste: Taste) -> f64 {
        let profile = BandProfile::of(band);
        clamp01(
            0.55 * self.affordability(band)
                + 0.3 * self.quality
                + 0.15 * profile.preference(wanted, self.tenure)
                + TASTE * (2.0 * self.liking(taste) - 1.0),
        )
    }
}

/// A building's homes for sale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Purchase {
    pub price: f64,
    /// Of the loan and the upkeep.
    pub monthly_cost: f64,
}

const LOAN_TO_VALUE: f64 = 0.8;
const LOAN_MONTHS: f64 = 360.0;
const YEARLY_UPKEEP_RATE: f64 = 0.015;

impl Purchase {
    /// A home sells for what its rent is worth at an interest rate.
    pub fn worth(asking_rent: f64, interest_rate: f64) -> Self {
        let yield_rate = (0.045 + 0.4 * interest_rate).clamp(0.05, 0.09);
        let price = asking_rent * 12.0 / yield_rate;
        let loan = price * LOAN_TO_VALUE;
        let payment = level_payment(loan, interest_rate, LOAN_MONTHS);
        Self {
            price,
            monthly_cost: payment + price * YEARLY_UPKEEP_RATE / 12.0,
        }
    }
}

/// What to pay each month to be rid of a loan after that many months.
pub fn level_payment(loan: f64, yearly_rate: f64, months: f64) -> f64 {
    let rate = yearly_rate / 12.0;
    if rate == 0.0 {
        return loan / months;
    }
    let growth = pow(1.0 + rate, months);
    loan * rate * growth / (growth - 1.0)
}

/// All homes of the city.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Market {
    pub interest_rate: f64,
    /// Two for each building, in the order of their addresses, rentals first.
    offers: Vec<Offer>,
    /// One for each building.
    purchases: Vec<Purchase>,
    /// What the offers come from, in the same order.
    quotes: Vec<Quote>,
    help: Help,
    incomes: Incomes,
    /// Offers by position and their scores, for each taste, band and then each tenure that
    /// people want. The best is first, then the cheapest.
    ranked: ForEach<Vec<(f64, usize)>>,
    /// Where each offer is in those lists. `CLOSED` if it is not.
    positions: ForEach<Vec<u32>>,
}

const CLOSED: u32 = u32::MAX;

/// Something for each taste, band and then each tenure that people want.
type ForEach<T> = [[[T; 2]; 3]; TASTES.len()];

impl Market {
    pub fn new(
        interest_rate: f64,
        buildings: Vec<(Address, &'static Definition, Quote)>,
    ) -> Result<Self, Invalid> {
        Self::with_aid(
            &Workers::default(),
            interest_rate,
            buildings,
            Help::None,
            Incomes::default(),
            |_| false,
        )
    }

    /// The city helps people with low incomes to pay their rent, and owns the buildings in
    /// some cells.
    pub fn with_aid(
        cores: &Workers,
        interest_rate: f64,
        buildings: Vec<(Address, &'static Definition, Quote)>,
        help: Help,
        incomes: Incomes,
        is_public: impl Fn(usize) -> bool,
    ) -> Result<Self, Invalid> {
        let is_price = |value: f64| value.is_finite() && value >= 0.0;
        let mut buildings = buildings;
        buildings.sort_by_key(|(address, ..)| *address);
        let is_valid = is_price(interest_rate)
            && buildings
                .iter()
                .all(|(_, _, quote)| is_price(quote.asking_rent) && quote.quality.is_finite())
            && buildings.is_sorted_by(|a, b| a.0 < b.0);
        if !is_valid {
            return Err(Invalid("home prices"));
        }
        let worth = |quote: &Quote| Purchase::worth(quote.asking_rent, interest_rate);
        let purchases: Vec<_> = buildings.iter().map(|(.., quote)| worth(quote)).collect();
        let offers = buildings.iter().zip(&purchases);
        let offers = offers.flat_map(|((address, definition, quote), purchase)| {
            let is_public = is_public(address.cell);
            let (room, rent) = if is_public {
                let most = quote.public_rent.unwrap_or(public_homes::RENT);
                let rent = f64::min(quote.asking_rent, most);
                (Room::of_public(definition), rent)
            } else {
                let most = quote.most_rent.unwrap_or(f64::INFINITY);
                (Room::of(definition), f64::min(quote.asking_rent, most))
            };
            TENURES.map(|tenure| Offer {
                address: *address,
                tenure,
                capacity: room.of_tenure(tenure),
                monthly_cost: match tenure {
                    Tenure::Renter => rent,
                    Tenure::Owner => purchase.monthly_cost,
                },
                aid: match tenure {
                    Tenure::Renter => aid(help, rent, incomes),
                    Tenure::Owner => 0.0,
                },
                held_back: match tenure {
                    Tenure::Renter if !is_public => quote.asking_rent - rent,
                    Tenure::Renter | Tenure::Owner => 0.0,
                },
                quality: quote.quality.score(),
                likes: quote.quality.likes(),
                is_public,
                incomes,
            })
        });
        let offers: Vec<_> = offers.collect();
        let bands = BANDS.len() * TENURES.len();
        let ranked = cores.map(
            TASTES.len() * bands,
            || (),
            |(), at| {
                let (taste, at) = (TASTES[at / bands], at % bands);
                let (band, wanted) = (BANDS[at / TENURES.len()], TENURES[at % TENURES.len()]);
                rank(&offers, band, wanted, taste)
            },
        );
        let mut ranked = ranked.into_iter();
        let mut next = || ranked.next().expect("there is a list for each");
        let ranked = TASTES.map(|_| BANDS.map(|_| TENURES.map(|_| next())));
        let positions = |ranked: &Vec<(f64, usize)>| {
            let mut positions = vec![CLOSED; offers.len()];
            for (position, &(_, at)) in (0..).zip(ranked) {
                positions[at] = position;
            }
            positions
        };
        let positions = ranked.each_ref().map(|by_band| {
            let by_band = by_band.each_ref();
            by_band.map(|by_tenure| by_tenure.each_ref().map(positions))
        });
        Ok(Self {
            interest_rate,
            quotes: buildings.into_iter().map(|(.., quote)| quote).collect(),
            help,
            incomes,
            ranked,
            positions,
            offers,
            purchases,
        })
    }

    /// As it was saved. The city now owns the buildings in some cells.
    ///
    /// # Errors
    ///
    /// Returns an error if a building has no homes, is there twice or has a wrong number.
    pub(crate) fn load(
        saved: &SavedHomePrices,
        grid: Grid,
        home_at: impl Fn(usize) -> Option<&'static Definition>,
        is_public: impl Fn(usize) -> bool,
    ) -> Result<Self, Invalid> {
        let is_price = |value: f64| value.is_finite() && value >= 0.0;
        let wages = <[f64; SKILLS]>::try_from(saved.wages.as_slice());
        let incomes = Incomes {
            raise: saved.raise,
            for_child: saved.for_child,
            only_poor: saved.only_poor,
            wages: wages.map_err(|_| Invalid("home prices"))?,
        };
        // Work always costs something.
        let is_paid = |wage: &f64| wage.is_finite() && *wage > -1.0;
        if !is_price(incomes.raise)
            || !is_price(incomes.for_child)
            || (incomes.only_poor && incomes.for_child == 0.0)
            || !incomes.wages.iter().all(is_paid)
        {
            return Err(Invalid("home prices"));
        }
        let buildings = saved.buildings.iter().map(|it| -> Result<_, Invalid> {
            let cell = grid.cell_at(it.x, it.y).ok_or(Invalid("home prices"))?;
            let quote = Quote {
                cell,
                asking_rent: it.rent,
                most_rent: it.most_rent,
                public_rent: it.public_rent,
                quality: LivingQuality {
                    person_accessibility: it.access,
                    service_quality: it.services,
                    neighborhood_quality: it.neighborhood,
                    utility_ratio: it.utilities,
                    schools: it.schools,
                    clinics: it.clinics,
                    parks: it.parks,
                    quiet: it.quiet,
                },
            };
            let is_valid = quote.quality.is_finite()
                && quote.most_rent.is_none_or(is_price)
                && quote
                    .public_rent
                    .is_none_or(|it| is_price(it) && is_public(cell));
            let definition = home_at(cell)
                .filter(|_| is_valid)
                .ok_or(Invalid("home prices"))?;
            Ok((Address::new(cell, grid.width), definition, quote))
        });
        let buildings = buildings.collect::<Result<_, _>>()?;
        Self::with_aid(
            &Workers::default(),
            saved.interest_rate,
            buildings,
            saved.help,
            incomes,
            is_public,
        )
    }

    /// For buildings that still have homes.
    pub(crate) fn saved(&self, width: usize, has_homes: impl Fn(usize) -> bool) -> SavedHomePrices {
        let quotes = self.quotes.iter().filter(|it| has_homes(it.cell));
        let buildings = quotes.map(|quote| SavedHomePrice {
            x: (quote.cell % width) as f64,
            y: (quote.cell / width) as f64,
            rent: quote.asking_rent,
            most_rent: quote.most_rent,
            public_rent: quote.public_rent,
            access: quote.quality.person_accessibility,
            services: quote.quality.service_quality,
            neighborhood: quote.quality.neighborhood_quality,
            utilities: quote.quality.utility_ratio,
            schools: quote.quality.schools,
            clinics: quote.quality.clinics,
            parks: quote.quality.parks,
            quiet: quote.quality.quiet,
        });
        SavedHomePrices {
            interest_rate: self.interest_rate,
            help: self.help,
            raise: self.incomes.raise,
            for_child: self.incomes.for_child,
            only_poor: self.incomes.only_poor,
            wages: self.incomes.wages.to_vec(),
            buildings: buildings.collect(),
        }
    }

    pub fn offers(&self) -> &[Offer] {
        &self.offers
    }

    /// Each building with its homes for rent, for sale, and what those cost.
    pub fn buildings(&self) -> impl Iterator<Item = (&Offer, &Offer, &Purchase)> {
        let pairs = self.offers.as_chunks::<2>().0.iter().zip(&self.purchases);
        pairs.map(|([rental, owned], purchase)| (rental, owned, purchase))
    }

    /// The rent for a home in a building, and what one costs. None if nobody lives there.
    pub fn prices_at(&self, address: Address) -> Option<(f64, f64)> {
        let pairs = self.offers.as_chunks::<2>().0;
        let at = pairs.binary_search_by_key(&address, |[rental, _]| rental.address);
        let at = at.ok()?;
        Some((pairs[at][0].monthly_cost, self.purchases[at].price))
    }

    /// The same homes and rents if the city helped nobody.
    #[cfg(test)]
    pub(crate) fn without_aid(mut self) -> Self {
        self.offers.iter_mut().for_each(|it| it.aid = 0.0);
        self
    }

    pub fn offer(&self, address: Address, tenure: Tenure) -> Option<&Offer> {
        Some(&self.offers[self.place_of(address, tenure)?])
    }

    /// What a home costs those who live there in a month. One without a price costs nothing.
    pub(crate) fn cost_of(&self, home: Home) -> f64 {
        let offer = self.offer(home.address, home.tenure);
        offer.map_or(0.0, |offer| offer.cost_for(home.band))
    }

    /// What the city pays of that to their landlord.
    pub(crate) fn aid_of(&self, home: Home) -> f64 {
        let offer = self.offer(home.address, home.tenure);
        offer.map_or(0.0, |offer| offer.monthly_cost - offer.cost_for(home.band))
    }

    /// Where an offer is in the list of them.
    pub(crate) fn place_of(&self, address: Address, tenure: Tenure) -> Option<usize> {
        let wanted = (address, tenure);
        let find = |offer: &Offer| (offer.address, offer.tenure).cmp(&wanted);
        self.offers.binary_search_by(find).ok()
    }

    /// How much people like each offer, and where that is in the list of them. The best
    /// comes first.
    pub(crate) fn ranked(&self, band: Band, wanted: Tenure, taste: Taste) -> &[(f64, usize)] {
        &self.ranked[taste as usize][band as usize][wanted as usize]
    }

    /// Where an offer is in what `ranked` returns, if people of that band can live there.
    pub(crate) fn rank_of(
        &self,
        at: usize,
        band: Band,
        wanted: Tenure,
        taste: Taste,
    ) -> Option<usize> {
        let position = self.positions[taste as usize][band as usize][wanted as usize][at];
        (position != CLOSED).then_some(position as usize)
    }
}

fn rank(offers: &[Offer], band: Band, wanted: Tenure, taste: Taste) -> Vec<(f64, usize)> {
    let scores = offers.iter().map(|offer| offer.score(band, wanted, taste));
    let scores = scores.zip(0..);
    let mut ranked: Vec<_> = scores
        .filter(|&(_, at)| offers[at].is_open_to(band))
        .collect();
    ranked.sort_by(|(a_score, a), (b_score, b)| {
        let best_first = b_score.total_cmp(a_score);
        best_first.then_with(|| {
            offers[*a]
                .cost_for(band)
                .total_cmp(&offers[*b].cost_for(band))
        })
    });
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_follow_the_names_of_buildings() {
        let width = 40;
        let address = |x, y| Address::new(x + y * width, width);
        assert_eq!(address(3, 14).building_id(), "building:lot:3,14");
        let in_order = [address(1, 1), address(1, 12), address(1, 2), address(10, 0)];
        assert!(in_order.is_sorted());
        assert!(in_order[1].before_bar() < in_order[0].before_bar());
        assert!(in_order[0].before_bar() < in_order[2].before_bar());
    }

    #[test]
    fn a_loan_without_interest_is_paid_back_in_equal_parts() {
        let Purchase {
            price,
            monthly_cost,
        } = Purchase::worth(1_000.0, 0.0);
        assert_eq!(price, 240_000.0);
        assert_eq!(monthly_cost, 192_000.0 / 360.0 + 300.0);
    }

    #[test]
    fn a_home_of_twice_the_fair_price_is_not_affordable() {
        let incomes = Incomes::default();
        assert_eq!(incomes.affordability(Band::Lower, 525.0), 1.0);
        assert_eq!(incomes.affordability(Band::Lower, 1_050.0), 0.0);
        assert!(!incomes.is_burdened(Band::Lower, 525.0));
        assert!(incomes.is_burdened(Band::Lower, 526.0));
    }
}
