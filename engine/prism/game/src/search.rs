//! Finds tools, panels, map layers, land parcels, problems, places, homes, streets, districts, lines and people.

use std::collections::{BTreeMap, BTreeSet};

use prism_city::city::City;
use prism_domain::buildings::LotBuildingStatus;

use crate::alerts::Remedy;
use crate::news::News;
use crate::overlays::Layer;
use crate::panels::economy::sector_name;
use crate::panels::escape;
use crate::panels::rows::capitalized;
use crate::panels::transit::mode_name;
use crate::tools::{TOOLS, Tool};

/// How many the list shows at most.
const MOST: usize = 20;
const ON_THE_MAP: &str = "On the map";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Tool(&'static str),
    Go(Remedy),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub kind: &'static str,
    pub title: String,
    pub target: Target,
}

/// What a search found, the best first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    /// Whether players asked for anything.
    is_asked: bool,
    pub shown: Vec<Found>,
    pub more: usize,
}

/// Other words for tools, by the name of the tool in the page.
const TOOL_WORDS: [(&str, &str); 41] = [
    ("inspect", "look select click"),
    ("road-local", "street"),
    ("road-collector", "street"),
    ("road-arterial", "street avenue highway"),
    ("traffic-signal", "light junction crossing"),
    ("roundabout", "junction crossing circle"),
    ("toll-point", "road money charge"),
    ("zone-residential", "homes houses housing people"),
    (
        "zone-apartments",
        "homes housing people dense density towers upzone",
    ),
    ("zone-commercial", "shops offices stores jobs"),
    (
        "zone-mixed",
        "mixed use homes above shops offices housing downtown",
    ),
    ("zone-industrial", "factories industry jobs"),
    (
        "policy-area",
        "district rules taxes traffic height limit services",
    ),
    ("power", "electricity energy station"),
    ("water", "plant pump sewage"),
    ("landfill", "garbage waste trash"),
    ("heat-plant", "heating cold winter warm gas"),
    ("service-fire", "department"),
    ("service-police", "crime safety department"),
    ("service-clinic", "health healthcare doctor"),
    ("service-hospital", "health healthcare doctor"),
    ("service-school", "education pupils"),
    (
        "service-high-school",
        "education teenagers students secondary",
    ),
    ("service-landfill", "garbage trash landfill"),
    ("service-recycling", "garbage waste trash"),
    (
        "college",
        "education training trades degrees skills students workers",
    ),
    ("library", "books reading culture visitors hours"),
    (
        "shelter",
        "homeless homelessness beds people without a home",
    ),
    ("cemetery", "funerals graves deaths dead hearses burial"),
    ("crematorium", "funerals deaths dead hearses"),
    ("park-pocket", "green trees festival"),
    ("park-playground", "park children festival"),
    ("park-court", "park festival"),
    ("hotel", "visitors guests tourists rooms"),
    ("hotel-grand", "visitors guests tourists rooms"),
    ("stadium", "sport football match club tickets"),
    ("transit-stop", "bus"),
    ("transit-metro-station", "transit rail train subway"),
    ("transit-bus-depot", "transit garage vehicles"),
    ("transit-rail-yard", "transit metro train depot"),
    ("bulldoze", "demolish remove delete clear"),
];

/// The title, the panel, the part of it and other words.
const PANELS: &[(&str, &str, Option<&str>, &str)] = &[
    ("City", "city", None, "overview"),
    (
        "Difficulty",
        "city",
        Some("difficulty-status"),
        "sandbox easy hard level",
    ),
    (
        "Public opinion",
        "city",
        Some("opinion"),
        "approval mayor election vote satisfied opponent candidate council",
    ),
    (
        "Who finds nothing",
        "city",
        Some("unmatched"),
        "jobs unemployed homeless homes shortage reach full schools services why",
    ),
    ("Goals", "city", Some("goals"), "aims achievements"),
    (
        "Grants",
        "city",
        Some("grants"),
        "region money project offer",
    ),
    (
        "Referendum",
        "city",
        Some("referendum"),
        "council vote ask allow higher taxes new bonds election",
    ),
    (
        "Petitions",
        "city",
        Some("petitions"),
        "residents ask promise decline signatures vote",
    ),
    (
        "City hall",
        "city",
        Some("oversight"),
        "auditors fraud scandal corruption trust oversight unexplained trial court lawyers judges",
    ),
    (
        "Protests",
        "city",
        Some("protests"),
        "march demonstration street police talk angry residents",
    ),
    (
        "Carbon footprint",
        "city",
        Some("carbon"),
        "emissions clean power climate agreement region environment",
    ),
    (
        "Weather",
        "city",
        Some("weather"),
        "heat wave temperature climate",
    ),
    (
        "Cooling centers",
        "city",
        Some("cooling-centers"),
        "heat wave",
    ),
    ("Water and droughts", "city", Some("drought"), "rain dry"),
    ("Water saving", "city", Some("water-saving"), "drought"),
    (
        "Storms",
        "city",
        Some("storms"),
        "wind trees crews disaster",
    ),
    (
        "Flood insurance",
        "city",
        Some("floods"),
        "insurers premium cover repairs damage recovery money",
    ),
    (
        "Air",
        "city",
        Some("air"),
        "pollution smog filters factories wind",
    ),
    (
        "Earthquakes",
        "city",
        Some("earthquakes"),
        "disaster shaking rubble",
    ),
    (
        "Safer buildings",
        "city",
        Some("safer-buildings"),
        "earthquakes strengthen prepare crews",
    ),
    (
        "Inspections",
        "city",
        Some("inspections"),
        "inspectors rules fines orders repair owners condition",
    ),
    (
        "Rebuilding after disasters",
        "city",
        Some("rebuilding"),
        "floods earthquakes reconstruction repairs damage recovery stronger crews",
    ),
    (
        "Floods",
        "city",
        Some("floods"),
        "river lake water barriers disaster",
    ),
    ("Flu", "city", Some("flu"), "sick illness health"),
    (
        "Schools",
        "city",
        Some("attendance"),
        "education pupils children attendance free meals lunch school bus buses",
    ),
    (
        "Justice",
        "city",
        Some("justice"),
        "crime prison jail court police sentence training rehabilitation",
    ),
    (
        "Long-term illness",
        "city",
        Some("long-illness"),
        "sick chronic asthma diabetes health air stress",
    ),
    (
        "Check-ups",
        "city",
        Some("checkups"),
        "prevention doctor clinic health ill",
    ),
    (
        "Closing schools during the flu",
        "city",
        Some("flu-distance"),
        "flu health distance work home rules epidemic",
    ),
    (
        "Laboratory against the flu",
        "city",
        Some("laboratory"),
        "early warning sewage health disease",
    ),
    ("Vaccinations", "city", Some("vaccinations"), "flu health"),
    (
        "On the streets",
        "city",
        Some("find"),
        "find car walker bus truck follow",
    ),
    (
        "Parking meters",
        "city",
        Some("parking-rate"),
        "street price",
    ),
    ("Tolls", "city", Some("toll-rate"), "road price"),
    (
        "Tolls that follow traffic",
        "city",
        Some("toll-mode"),
        "road price congestion busy rush hour peak",
    ),
    (
        "Transit",
        "transit",
        None,
        "bus tram metro lines public transport",
    ),
    (
        "New transit line",
        "transit",
        Some("transit-name"),
        "bus create route",
    ),
    (
        "Transit fares",
        "transit",
        Some("transit-fare"),
        "ticket price bus",
    ),
    ("Economy", "economy", None, "firms trade jobs industry"),
    ("Housing", "housing", None, "homes rent policy"),
    (
        "Rent assistance",
        "housing",
        Some("rent-assistance"),
        "help affordable homes poor low income subsidy vouchers",
    ),
    (
        "Rent limit",
        "housing",
        Some("rent-limit"),
        "rents control cap freeze owners landlord",
    ),
    (
        "Minimum wage",
        "housing",
        Some("minimum-wage"),
        "wages incomes work firms pay poor poverty jobs",
    ),
    (
        "Evictions",
        "housing",
        Some("evictions"),
        "arrears rent debt court landlord owners homeless",
    ),
    (
        "Incomes & Poverty",
        "housing",
        Some("wealth"),
        "poor inequality savings wealth gap",
    ),
    (
        "Stress",
        "housing",
        Some("stress"),
        "worries unhappy families noise",
    ),
    ("Budget", "budget", None, "money finance"),
    ("Tax rates", "budget", Some("tax"), "taxes money income"),
    (
        "Compare tax rates",
        "budget",
        Some("tax-scenario"),
        "taxes scenario",
    ),
    (
        "Service funding",
        "budget",
        Some("service-budget"),
        "fire police health education money",
    ),
    (
        "Subsidies for firms",
        "budget",
        Some("subsidy-share"),
        "business support help companies shops factories warehouses wages jobs",
    ),
    (
        "Tax on emissions",
        "city",
        Some("emission-tax"),
        "air pollution dirty factories filters smoke environment money",
    ),
    (
        "Names of districts",
        "city",
        Some("reputation"),
        "neighborhood quarter good bad fame",
    ),
    (
        "What the city is known for",
        "economy",
        Some("specialties"),
        "trade specialty promote fairs courses industry identity",
    ),
    (
        "Chronicle",
        "city",
        Some("chronicle"),
        "history past years events archive milestones",
    ),
    (
        "Public hearings",
        "city",
        Some("hearings"),
        "neighbors permits building protests objections",
    ),
    (
        "Seasons and winter market",
        "budget",
        Some("winter-market"),
        "visitors tourists summer hotels season",
    ),
    (
        "Hotel room prices",
        "budget",
        Some("hotel-pricing"),
        "visitors tourists winter summer hotels season room prices rates discount premium",
    ),
    (
        "Culture and traditions",
        "city",
        Some("culture"),
        "clubs choirs theater arts funding neighborhoods",
    ),
    (
        "Credit history and rating",
        "budget",
        Some("credit-history"),
        "lenders bonds trust debt interest",
    ),
    (
        "Advertising for the city",
        "budget",
        Some("advertising"),
        "visitors brand tourism campaign hotels",
    ),
    (
        "Bargaining about grants",
        "city",
        Some("bargain"),
        "region money time offer negotiate",
    ),
    (
        "Crowds of visitors",
        "budget",
        Some("crowds"),
        "tourists hotels rooms limit residents",
    ),
    (
        "Deadlines for permits",
        "city",
        Some("deadlines"),
        "building faster procedure staff homes",
    ),
    (
        "Graduates who leave",
        "economy",
        Some("stay-grants"),
        "college degree trade skills stay brain drain",
    ),
    (
        "Skilled workers from outside",
        "economy",
        Some("recruiting"),
        "migration jobs degrees trades moving",
    ),
    (
        "Family allowance",
        "housing",
        Some("families"),
        "children money parents poverty support",
    ),
    (
        "Lights in parks",
        "city",
        Some("park-lights"),
        "night safety crime police lamps dark",
    ),
    (
        "Apprentices",
        "economy",
        Some("apprentices"),
        "training unemployed trades learn firms",
    ),
    (
        "Ground water and deep wells",
        "city",
        Some("wells"),
        "drought pump aquifer supply",
    ),
    (
        "Building code",
        "city",
        Some("building-code"),
        "standards resilience stronger earthquake flood new",
    ),
    (
        "Ramps and lifts",
        "city",
        Some("step-free"),
        "accessibility disability wheelchair work step",
    ),
    (
        "Groups of neighbors",
        "city",
        Some("community"),
        "community clubs associations volunteers social neighbors help",
    ),
    (
        "Family doctors",
        "city",
        Some("family-doctors"),
        "health primary care general practitioner patients clinics",
    ),
    (
        "Electric cars",
        "city",
        Some("electric-cars"),
        "charging points fuel exhaust air pollution carbon vehicles power",
    ),
    (
        "Warnings of disasters",
        "city",
        Some("warnings"),
        "sirens drills alarm storm flood earthquake hurt evacuation safety",
    ),
    (
        "Programs in parks",
        "city",
        Some("park-programs"),
        "sports classes courses yoga parks playground events visitors",
    ),
    (
        "Programs in parks",
        "city",
        Some("park-programs"),
        "sports classes courses yoga parks playground visitors",
    ),
    (
        "City radio",
        "city",
        Some("city-radio"),
        "broadcaster station media press voters news television",
    ),
    (
        "Tax on cars",
        "city",
        Some("car-tax"),
        "vehicles drivers traffic congestion revenue ownership",
    ),
    (
        "Fire crews from other towns",
        "city",
        Some("fire-aid"),
        "mutual aid neighbors brigade firefighters agreement",
    ),
    (
        "Loans of new firms",
        "city",
        Some("loan-guarantees"),
        "guarantee banks startups insolvency vouch",
    ),
    (
        "Tax on wages",
        "city",
        Some("wage-tax"),
        "income tax payroll workers earnings revenue",
    ),
    (
        "Wages for apprentices",
        "city",
        Some("apprentice-wages"),
        "training trade skills workers pay",
    ),
    (
        "Campaign for districts",
        "city",
        Some("image-campaign"),
        "reputation image bad name neighborhood marketing",
    ),
    (
        "Rule on debt",
        "city",
        Some("debt-rule"),
        "fiscal limit bonds borrowing promise interest",
    ),
    (
        "Plans for debts",
        "city",
        Some("debt-advice"),
        "households owe rent arrears pay back advice",
    ),
    (
        "Leased fields",
        "city",
        Some("fields"),
        "farms farmers agriculture crops soil fertility irrigation land",
    ),
    (
        "Timber",
        "city",
        Some("woods"),
        "forest trees wood cut forestry logging",
    ),
    (
        "Credits",
        "city",
        Some("credits"),
        "about licenses authors libraries terms made by",
    ),
    (
        "Service tunnels",
        "city",
        Some("service-tunnels"),
        "underground pipes cables repair crews maintenance breakdown",
    ),
    (
        "Research licences",
        "city",
        Some("research-licences"),
        "college knowledge patents sell firms income licenses",
    ),
    (
        "Cleaning dirty ground",
        "city",
        Some("ground-cleaning"),
        "soil sewage pollution remediation reclamation contaminated land",
    ),
    (
        "Taxis",
        "city",
        Some("taxis"),
        "cab ride hailing taxi licenses driver passengers fare without a car",
    ),
    (
        "Fast internet",
        "city",
        Some("internet"),
        "telecom broadband fiber cables network home office remote work offices",
    ),
    (
        "Trees along streets",
        "city",
        Some("street-trees"),
        "tree green shade heat air pollution streets",
    ),
    (
        "Medicines",
        "city",
        Some("medicines"),
        "drugs pharmacy ill health",
    ),
    (
        "Opening hours",
        "city",
        Some("opening-hours"),
        "night bars shops late noise",
    ),
    (
        "Counselors",
        "city",
        Some("counselors"),
        "mental health stress therapy worries clinic",
    ),
    (
        "Petitions of firms",
        "economy",
        Some("appeals"),
        "lobby business tax promise trust founders",
    ),
    (
        "Banks",
        "economy",
        Some("banks"),
        "interest savings deposits mortgages lending risk",
    ),
    (
        "Sectors",
        "economy",
        Some("sectors"),
        "industry stocks flows equipment investment goods cash debt why",
    ),
    (
        "Clusters of firms",
        "economy",
        Some("clusters"),
        "factories trade sector industry neighbors output",
    ),
    (
        "Changes of course",
        "city",
        Some("reversals"),
        "voters rules reversal plan mind promises votes",
    ),
    (
        "Room tax",
        "budget",
        Some("room-tax"),
        "hotels guests visitors tourism price",
    ),
    (
        "Pensions of city staff",
        "budget",
        Some("pensions"),
        "retirement fund claims staff wages debt promise",
    ),
    (
        "Profit tax",
        "budget",
        Some("profit-tax"),
        "business taxes firms companies corporate money income",
    ),
    (
        "Water charges",
        "budget",
        Some("water-price"),
        "price money tariffs firms",
    ),
    (
        "Utility board",
        "budget",
        Some("utility-board"),
        "water sewage price independent experts",
    ),
    (
        "Sewage charges",
        "budget",
        Some("sewage-price"),
        "wastewater price money tariffs firms",
    ),
    (
        "Help with water bills",
        "budget",
        Some("social-tariff"),
        "low incomes poor sewage price free discount",
    ),
    (
        "Renewals",
        "budget",
        Some("renewal-budget"),
        "overhaul worn repair vehicles fleet building condition",
    ),
    (
        "Reserve fund",
        "budget",
        Some("reserve-fund"),
        "savings set aside bad times money",
    ),
    (
        "Bonds",
        "budget",
        Some("bond-status"),
        "loan debt borrow credit money",
    ),
    (
        "Help from the region",
        "budget",
        Some("rescue"),
        "rescue bankrupt default emergency debt recovery money",
    ),
    (
        "Municipal cash statement",
        "budget",
        Some("municipal-cash-statement"),
        "payments money",
    ),
    ("News", "news", None, "problems alerts messages mute"),
    (
        "Newspapers",
        "news",
        Some("newspapers"),
        "press reporters scandal secret books transparency media",
    ),
];

/// The title as the page has it, the kind of layer, the name of the view and other words.
const LAYERS: [(&str, Layer, &str, &str); 54] = [
    (
        "Congestion",
        Layer::Traffic,
        "congestion",
        "traffic jam delay",
    ),
    ("Speed", Layer::Traffic, "speed", "traffic cars"),
    ("Volume", Layer::Traffic, "volume", "traffic cars"),
    ("Bottlenecks", Layer::Traffic, "bottlenecks", "traffic jam"),
    (
        "What drivers know",
        Layer::Traffic,
        "detail",
        "traffic detail level watch flows cars",
    ),
    ("Combined quality", Layer::Service, "quality", "services"),
    ("Fire", Layer::Service, "fire", "service station"),
    ("Police", Layer::Service, "police", "service crime safety"),
    (
        "Healthcare",
        Layer::Service,
        "healthcare",
        "service hospital clinic",
    ),
    ("Education", Layer::Service, "education", "service school"),
    ("Waste", Layer::Service, "garbage", "service garbage trash"),
    (
        "Landfill closure readiness",
        Layer::Service,
        "landfill-readiness",
        "waste garbage",
    ),
    ("Parks within a walk", Layer::Service, "parks", "green"),
    ("Heat risk", Layer::Service, "heat", "heat wave cooling"),
    ("Flu", Layer::Service, "flu", "sick illness"),
    (
        "Long-term illness",
        Layer::Service,
        "illness",
        "sick chronic health",
    ),
    ("Flood risk", Layer::Service, "floods", "river lake water"),
    (
        "Dirty air",
        Layer::Service,
        "air",
        "pollution smog wind factories",
    ),
    (
        "Noise",
        Layer::Service,
        "noise",
        "loud streets traffic quiet",
    ),
    (
        "Power lines",
        Layer::Service,
        "power-lines",
        "electricity grid load blackout full",
    ),
    (
        "Water pipes",
        Layer::Service,
        "water-pipes",
        "sewers load full supply",
    ),
    (
        "Heating",
        Layer::Service,
        "heating",
        "heat cold pipes insulation winter",
    ),
    (
        "Dirty ground",
        Layer::Service,
        "dirty-ground",
        "sewage pollution soil contamination",
    ),
    (
        "Earthquake risk",
        Layer::Service,
        "earthquakes",
        "disaster soil ground",
    ),
    (
        "Condition of buildings",
        Layer::Service,
        "condition",
        "inspections inspectors orders wear old repair",
    ),
    (
        "Routes / modes",
        Layer::Transit,
        "routes",
        "transit bus lines",
    ),
    ("Stop access", Layer::Transit, "access", "transit bus walk"),
    (
        "Ridership",
        Layer::Transit,
        "ridership",
        "transit bus passengers",
    ),
    ("Crowding", Layer::Transit, "crowding", "transit bus full"),
    ("Average wait", Layer::Transit, "wait", "transit bus time"),
    (
        "Reliability",
        Layer::Transit,
        "reliability",
        "transit bus late",
    ),
    (
        "Mode share",
        Layer::Transit,
        "mode-share",
        "transit car walk",
    ),
    (
        "Person accessibility",
        Layer::Transit,
        "accessibility",
        "transit",
    ),
    (
        "Firm health",
        Layer::Economy,
        "firm-health",
        "economy business",
    ),
    ("Jobs", Layer::Economy, "jobs", "economy work"),
    (
        "Production stock",
        Layer::Economy,
        "production",
        "economy goods",
    ),
    ("Shortages", Layer::Economy, "shortages", "economy goods"),
    (
        "Freight volume",
        Layer::Economy,
        "freight-volume",
        "economy trucks",
    ),
    (
        "Freight routes",
        Layer::Economy,
        "freight-routes",
        "economy trucks",
    ),
    (
        "Logistics delay",
        Layer::Economy,
        "logistics-delay",
        "economy trucks",
    ),
    (
        "Gateways",
        Layer::Economy,
        "gateways",
        "economy trade outside",
    ),
    (
        "Trade flow",
        Layer::Economy,
        "trade-flow",
        "economy import export",
    ),
    (
        "Clusters of firms",
        Layer::Economy,
        "clusters",
        "factories trade sector industry together",
    ),
    (
        "Housing affordability",
        Layer::Housing,
        "affordability",
        "homes rent cost",
    ),
    (
        "Residential occupancy",
        Layer::Housing,
        "occupancy",
        "homes housing empty",
    ),
    (
        "Owner / renter tenure",
        Layer::Housing,
        "tenure",
        "homes housing",
    ),
    (
        "Relocation pressure",
        Layer::Housing,
        "relocation-pressure",
        "homes housing moving",
    ),
    (
        "Redevelopment pressure",
        Layer::Housing,
        "redevelopment-pressure",
        "homes housing",
    ),
    (
        "Approval of the city",
        Layer::Housing,
        "approval",
        "opinion mayor vote",
    ),
    (
        "Poor households",
        Layer::Housing,
        "poverty",
        "income inequality",
    ),
    (
        "Jobs nearby",
        Layer::Housing,
        "jobs-nearby",
        "commute distance access land value downtown",
    ),
    (
        "People nearby",
        Layer::Economy,
        "people-nearby",
        "customers workers distance access land value downtown",
    ),
    (
        "Households under stress",
        Layer::Housing,
        "stress",
        "worries unhappy families",
    ),
    (
        "Names of districts",
        Layer::Housing,
        "names",
        "reputation neighborhood quarter good bad",
    ),
];

/// The title as the page has it, the value of the Land parcels choice, and other words.
const PARCEL_LAYERS: [(&str, &str, &str); 3] = [
    ("Cadastre", "cadastre", "land parcels boundaries frontage"),
    (
        "Zoning envelope",
        "zoning-envelope",
        "land parcels setback height",
    ),
    ("Redevelopment", "redevelopment", "land parcels pressure"),
];

fn words(text: &str) -> Vec<String> {
    let words = text.split(|it: char| !it.is_alphanumeric());
    let words = words.filter(|it| !it.is_empty());
    words.map(str::to_lowercase).collect()
}

/// How well something goes with what is typed, from 0 for the best.
fn rank(typed: &[String], title: &str, other: &str) -> Option<u8> {
    let title = words(title);
    if title == typed {
        return Some(0);
    }
    let starts = |word: &str, all: &[String]| all.iter().any(|it| it.starts_with(word));
    if typed.iter().all(|it| starts(it, &title)) {
        let is_first = title.first()?.starts_with(typed.first()?);
        return Some(if is_first { 1 } else { 2 });
    }
    let other = words(other);
    let is_in = |it: &String| starts(it, &title) || starts(it, &other);
    typed.iter().all(is_in).then_some(3)
}

fn label(tool: Tool) -> &'static str {
    let spec = TOOLS.iter().find(|it| it.tool == tool);
    spec.map_or("", |it| it.label)
}

/// What is on the map, by what it is called, with its cells.
fn places(city: &City) -> BTreeMap<&'static str, BTreeSet<usize>> {
    let mut places = BTreeMap::<_, BTreeSet<_>>::new();
    let mut add = |title: &'static str, cell| {
        places.entry(title).or_default().insert(cell);
    };
    for it in city.utilities().list() {
        add(label(Tool::Utility(it.kind)), it.cell);
    }
    for it in city.services().list() {
        add(label(Tool::Service(it.definition.kind)), it.cell);
    }
    for (cell, kind) in city.parks().list() {
        add(label(Tool::Park(kind)), cell);
    }
    for (cell, hotel) in city.hotels().list() {
        add(label(Tool::Hotel(hotel.kind)), cell);
    }
    if let Some(it) = city.stadium() {
        add(label(Tool::Stadium), it.cell());
    }
    if let Some(it) = city.training().college() {
        add(label(Tool::College), it.cell);
    }
    for (cell, _) in city.libraries().list() {
        add(label(Tool::Library), cell);
    }
    for cell in city.heating().plants() {
        add(label(Tool::HeatPlant), cell);
    }
    for (cell, it) in city.funerals().list() {
        add(label(Tool::Cemetery(it.kind)), cell);
    }
    for (cell, _) in city.shelters().list() {
        add(label(Tool::Shelter), cell);
    }
    for cell in city.public_homes().list() {
        add("City homes", cell);
    }
    for (cell, _) in city.heritage().list() {
        add("Protected building", cell);
    }
    for it in city.transit().stops().values() {
        add(label(Tool::Stop(it.kind)), it.cell);
    }
    for it in city.transit().fleet().depots().values() {
        add(label(Tool::Depot(it.kind)), it.cell);
    }
    for firm in city.economy().firms().filter(|it| !it.is_closed()) {
        if let Some(account) = &firm.account {
            add(sector_name(account.sector), firm.cell);
        }
    }
    places
}

fn position(city: &City, cell: usize) -> String {
    let width = city.world.terrain().grid.width;
    format!("({}, {})", cell % width, cell / width)
}

/// What goes with all words that are typed. Each may be only the start of a word.
pub fn search(city: &City, news: &News, typed: &str) -> Results {
    use crate::street_directory::Pair;
    match crate::street_directory::pair(
        city.roads().cells(),
        city.world.terrain().grid.width,
        typed,
    ) {
        Pair::Found { title, cell } => {
            return Results {
                is_asked: true,
                more: 0,
                shown: vec![Found {
                    kind: "Cross streets",
                    title,
                    target: Target::Go(Remedy::Place(cell)),
                }],
            };
        }
        Pair::Absent => {
            return Results {
                is_asked: true,
                ..Results::default()
            };
        }
        Pair::Fuzzy => {}
    }
    let typed = words(typed);
    if typed.is_empty() {
        return Results::default();
    }
    let mut found = Vec::new();
    let mut offer = |kind, title: &str, other: &str, target| {
        if let Some(rank) = rank(&typed, title, other) {
            let title = title.to_owned();
            found.push((
                rank,
                Found {
                    kind,
                    title,
                    target,
                },
            ));
        }
    };
    let tool_words = |label: &str| {
        let spec = TOOLS.iter().find(|it| it.label == label);
        let own = spec.and_then(|spec| TOOL_WORDS.iter().find(|it| it.0 == spec.id));
        own.map_or("", |it| it.1)
    };
    for spec in &TOOLS {
        let target = Target::Tool(spec.id);
        offer("Tool", spec.label, tool_words(spec.label), target);
    }
    for &(title, panel, part, other) in PANELS {
        let target = Target::Go(Remedy::Panel(panel, part));
        offer("Panel", title, other, target);
    }
    for (title, layer, name, other) in LAYERS {
        let target = Target::Go(Remedy::Layer(layer, name));
        offer("Map layer", title, other, target);
    }
    for (title, name, other) in PARCEL_LAYERS {
        let target = Target::Go(Remedy::Parcels(name));
        offer("Land parcels", title, other, target);
    }
    for item in news.now() {
        offer("Problem", &item.text, "", Target::Go(item.remedy));
    }
    for (title, cells) in places(city) {
        let count = cells.len();
        for (at, cell) in cells.into_iter().enumerate() {
            let name = if count == 1 {
                title.to_owned()
            } else {
                format!("{title} {} of {count}", at + 1)
            };
            let target = Target::Go(Remedy::Place(cell));
            offer(ON_THE_MAP, &name, tool_words(title), target);
        }
    }
    for (number, line) in city.transit().lines() {
        let other = format!("{} transit line", mode_name(line.mode));
        let target = Target::Go(Remedy::Line(number.get()));
        offer("Transit line", &line.name, &other, target);
    }
    let cells = city.world.terrain().grid.len();
    let mut districts = BTreeMap::<usize, (usize, String)>::new();
    for cell in 0..cells {
        if let Some((number, name)) = city.field_services().district_named(cell) {
            districts.entry(number).or_insert((cell, name.to_owned()));
        }
    }
    for (number, (cell, name)) in districts {
        let title = format!("District {number}");
        let target = Target::Go(Remedy::Place(cell));
        offer("District", &title, &name, target);
    }
    for (&cell, building) in city.buildings().on_lots() {
        let is_home = building.definition.has_homes();
        let is_open = building.status == LotBuildingStatus::Occupied;
        if is_home && is_open {
            let title = format!("Home {}", position(city, cell));
            let target = Target::Go(Remedy::Place(cell));
            offer("Home", &title, "house residential building", target);
        }
    }
    for (cell, road) in city.roads().cells().iter().enumerate() {
        let Some(road) = road else {
            continue;
        };
        let title = format!("{} road {}", capitalized(road.name()), position(city, cell));
        let target = Target::Go(Remedy::Place(cell));
        offer("Street", &title, "street", target);
    }
    if crate::street_directory::requested(&typed) {
        let grid = &city.world.terrain().grid;
        crate::street_directory::visit(city.roads().cells(), grid.width, |kind, title, cell| {
            let hints = if kind == "Cross streets" {
                "cross streets crossing junction intersection directory at and"
            } else {
                "named street directory"
            };
            offer(kind, &title, hints, Target::Go(Remedy::Place(cell)));
        });
    }
    for (cell, person) in city.named_people() {
        let title = format!(
            "{} {}, {} {}",
            person.first_name,
            person.last_name,
            person.years,
            position(city, cell)
        );
        let target = Target::Go(Remedy::Place(cell));
        offer("Person", &title, "resident people", target);
    }
    found.sort_by_key(|it| it.0);
    let more = found.len().saturating_sub(MOST);
    found.truncate(MOST);
    Results {
        is_asked: true,
        shown: found.into_iter().map(|it| it.1).collect(),
        more,
    }
}

impl Results {
    /// How much there is, for the line above the list.
    pub fn summary(&self) -> String {
        match (self.is_asked, self.shown.len(), self.more) {
            (false, ..) => String::new(),
            (_, 0, _) => "Nothing found. Try another word.".to_owned(),
            (_, count, 0) => format!("{count} found."),
            (_, count, more) => {
                format!("The first {count}. There are {more} more: type more to see them.")
            }
        }
    }

    pub fn html(&self) -> String {
        let shown = self.shown.iter().enumerate();
        let items = shown.map(|(at, it)| {
            format!(
                r#"<li><button type="button" data-found="{at}"><span>{}</span><small>{}</small></button></li>"#,
                escape(&it.title),
                it.kind
            )
        });
        items.collect()
    }
}

#[cfg(test)]
mod tests {
    use prism_city::services::ServiceKind;

    use super::*;
    use crate::alerts::alerts;
    use crate::overlays::{TransitView, View};

    const PAGE: &str = include_str!("../../web/src/page.html");

    fn living() -> (City, News) {
        let city = City::living().ok().unwrap();
        let mut news = News::default();
        news.update(&city, &alerts(&city));
        (city, news)
    }

    fn titles(typed: &str) -> Vec<String> {
        let (city, news) = living();
        let found = search(&city, &news, typed).shown;
        found.into_iter().map(|it| it.title).collect()
    }

    #[test]
    fn all_tools_panels_and_layers_can_be_found() {
        let (city, news) = living();
        let mut wanted: Vec<_> = TOOLS
            .iter()
            .map(|it| (it.label, Target::Tool(it.id)))
            .collect();
        for &(title, panel, part, _) in PANELS {
            assert!(PAGE.contains(&format!(r#"data-dock="{panel}""#)), "{panel}");
            if let Some(part) = part {
                let has = |end| PAGE.contains(&format!(" data-{part}{end}"));
                assert!(has(" ") || has("=") || has(">"), "{part}");
            }
            wanted.push((title, Target::Go(Remedy::Panel(panel, part))));
        }
        for (title, layer, name, _) in LAYERS {
            assert!(View::named(layer, name).is_some(), "{name}");
            let option = format!(r#"<option value="{name}">{title}</option>"#);
            assert!(PAGE.contains(&option), "{option}");
            wanted.push((title, Target::Go(Remedy::Layer(layer, name))));
        }
        for (title, name, _) in PARCEL_LAYERS {
            let option = format!(r#"<option value="{name}">{title}</option>"#);
            assert!(PAGE.contains(&option), "{option}");
            wanted.push((title, Target::Go(Remedy::Parcels(name))));
        }
        let fabric = PAGE.split(r#"id="urban-fabric-overlay""#).nth(1).unwrap();
        let fabric = fabric.split("</select>").next().unwrap();
        for line in fabric.lines() {
            let Some(value) = line.split("value=\"").nth(1) else {
                continue;
            };
            let value = value.split('"').next().unwrap();
            if value == "none" {
                continue;
            }
            let known = PARCEL_LAYERS.iter().any(|it| it.1 == value);
            assert!(known, "{value}");
        }
        for (title, target) in wanted {
            let found = search(&city, &news, title);
            assert!(found.shown.iter().any(|it| it.target == target), "{title}");
        }
        for (id, _) in TOOL_WORDS {
            assert!(TOOLS.iter().any(|it| it.id == id), "{id}");
        }
        let known: Vec<_> = LAYERS
            .iter()
            .filter_map(|it| View::named(it.1, it.2))
            .collect();
        for view in (0..).map_while(View::from_code) {
            let is_plain = view == View::Transit(TransitView::Plain);
            assert!(is_plain || known.contains(&view), "{view:?}");
        }
    }

    #[test]
    fn words_in_any_order_and_other_words_find_things() {
        assert_eq!(titles("  RATES tax ")[0], "Tax rates");
        assert_eq!(titles("loan"), ["Loans of new firms", "Bonds"]);
        assert!(titles("homes").contains(&"Residential zone".to_owned()));
        // What is called like that comes before what only has to do with it.
        assert_eq!(titles("water")[0], "Water works");
        assert_eq!(titles("flu")[0], "Flu");
        // Not in the middle of a word.
        assert!(!titles("oad").iter().any(|it| it.contains("road")));
        assert_eq!(titles("zzz"), [""; 0]);
    }

    #[test]
    fn places_on_the_map_can_be_found() {
        let (mut city, news) = living();
        let stations: Vec<_> = city
            .services()
            .list()
            .iter()
            .filter(|it| it.definition.kind == ServiceKind::FireStation)
            .map(|it| Target::Go(Remedy::Place(it.cell)))
            .collect();
        assert!(!stations.is_empty());
        let found = search(&city, &news, "fire station").shown;
        assert_eq!(found[0].target, Target::Tool("service-fire"));
        for station in stations {
            assert!(found.iter().any(|it| it.target == station));
        }
        let named = |city: &City| {
            let mut firms = city.economy().firms().filter(|it| it.is_open());
            firms.find_map(|it| Some((it.cell, sector_name(it.account.as_ref()?.sector))))
        };
        while named(&city).is_none() {
            city.step().unwrap();
        }
        let (cell, sector) = named(&city).unwrap();
        let found = search(&city, &news, sector).shown;
        let place = Target::Go(Remedy::Place(cell));
        assert!(found.iter().any(|it| it.target == place), "{sector}");
        let stops = search(&city, &news, "bus stop").shown;
        let stops: Vec<_> = stops.iter().filter(|it| it.kind == ON_THE_MAP).collect();
        assert_eq!(stops.len(), 4);
        assert_eq!(stops[0].title, "Transit stop 1 of 4");
    }

    #[test]
    fn homes_streets_districts_lines_and_people_can_be_found() {
        use prism_city::roads::RoadKind;

        let (city, news) = living();
        let found = search(&city, &news, "Market Street").shown;
        assert_eq!(found[0].kind, "Transit line");
        assert!(matches!(found[0].target, Target::Go(Remedy::Line(_))));

        let homes = search(&city, &news, "home").shown;
        assert!(homes.iter().any(|it| it.kind == "Home"));
        assert!(homes.iter().all(|it| it.kind == "Home"));

        let roads = city.roads().cells();
        let cell = roads.iter().position(|it| *it == Some(RoadKind::Arterial));
        let cell = cell.expect("an arterial road");
        let width = city.world.terrain().grid.width;
        let query = format!("arterial road {} {}", cell % width, cell / width);
        let found = search(&city, &news, &query).shown;
        let place = Target::Go(Remedy::Place(cell));
        assert!(
            found
                .iter()
                .any(|it| it.kind == "Street" && it.target == place)
        );

        let (home, person) = city.named_people().next().expect("a resident");
        let query = format!("{} {}", person.first_name, person.last_name);
        let found = search(&city, &news, &query).shown;
        let place = Target::Go(Remedy::Place(home));
        assert!(
            found
                .iter()
                .any(|it| it.kind == "Person" && it.target == place)
        );

        let found = search(&city, &news, "district 1").shown;
        assert_eq!(found[0].kind, "District");
        assert!(matches!(found[0].target, Target::Go(Remedy::Place(_))));
    }

    #[test]
    fn land_parcel_layers_can_be_found() {
        let (city, news) = living();
        let found = search(&city, &news, "cadastre").shown;
        assert_eq!(found[0].kind, "Land parcels");
        assert_eq!(found[0].title, "Cadastre");
        assert_eq!(found[0].target, Target::Go(Remedy::Parcels("cadastre")));

        let found = search(&city, &news, "zoning envelope").shown;
        assert_eq!(
            found[0].target,
            Target::Go(Remedy::Parcels("zoning-envelope"))
        );

        let found = search(&city, &news, "redevelopment").shown;
        assert_eq!(found[0].title, "Redevelopment");
        assert_eq!(
            found[0].target,
            Target::Go(Remedy::Parcels("redevelopment"))
        );

        let found = search(&city, &news, "land parcels").shown;
        let titles: Vec<_> = found.iter().map(|it| it.title.as_str()).collect();
        assert!(titles.contains(&"Cadastre"), "{titles:?}");
        assert!(titles.contains(&"Zoning envelope"), "{titles:?}");
        assert!(titles.contains(&"Redevelopment"), "{titles:?}");
    }

    #[test]
    fn problems_can_be_found() {
        let (mut city, mut news) = living();
        while news.now().is_empty() {
            city.step().unwrap();
            news.update(&city, &alerts(&city));
        }
        let problem = &news.now()[0];
        let found = search(&city, &news, &problem.text).shown;
        assert_eq!(found[0].target, Target::Go(problem.remedy));
        assert_eq!(found[0].kind, "Problem");
    }

    #[test]
    fn long_lists_end_and_say_so() {
        let (city, news) = living();
        let found = search(&city, &news, "s");
        assert_eq!(found.shown.len(), MOST);
        assert!(found.more > 0);
        let html = found.html();
        assert_eq!(html.matches("data-found=").count(), MOST);
        assert!(found.summary().contains(&format!("{} more", found.more)));

        let nothing = search(&city, &news, "zzz").summary();
        assert!(nothing.contains("Nothing found"), "{nothing}");
        let empty = search(&city, &news, "  ");
        assert_eq!(empty.shown, []);
        assert_eq!(
            (empty.summary(), empty.html()),
            (String::new(), String::new())
        );
    }
}

#[cfg(test)]
mod street_directory_tests {
    use super::*;

    #[test]
    fn actual_named_junction_is_searchable_inspectable_and_read_only() {
        let city = City::living().ok().unwrap();
        let news = News::default();
        let before = serde_json::to_vec(&city.saved()).unwrap();
        let cell = (0..city.roads().cells().len())
            .find(|&at| city.junction(at).is_some())
            .unwrap();
        let width = city.world.terrain().grid.width;
        let names = crate::street_directory::at(city.roads().cells(), width, cell).unwrap();
        let spoken = names.caption();
        let target = Target::Go(Remedy::Place(cell));
        let results = search(&city, &news, &spoken);
        assert!(
            results
                .shown
                .iter()
                .any(|it| it.kind == "Cross streets" && it.target == target),
            "{spoken}"
        );
        let inspect = crate::inspect::cell(&city, cell);
        assert!(inspect.lines.iter().any(|it| it.contains(&spoken)));
        assert_eq!(before, serde_json::to_vec(&city.saved()).unwrap());
        let loaded = City::load(&before).unwrap();
        assert_eq!(results, search(&loaded, &news, &spoken));
    }
}

#[cfg(test)]
mod exact_crossing_tests {
    use super::*;
    #[test]
    fn two_exact_names_reject_a_reversed_axis_match() {
        let city = City::living().ok().unwrap();
        let news = News::default();
        let request = "Lower Willow Street & Ivy Avenue 4";
        let found = search(&city, &news, request);
        assert_eq!(
            found.shown.len(),
            1,
            "two complete street names must never return the swapped street and avenue"
        );
        assert_eq!(found.more, 0);
        let swapped = search(&city, &news, "Lower Willow Avenue & Ivy Street 4");
        assert!(
            swapped
                .shown
                .iter()
                .all(|it| it.target != found.shown[0].target)
        );
        assert_eq!(
            found,
            search(&city, &news, "Ivy Avenue 4 at Lower Willow Street")
        );
        let missing = search(&city, &news, "Pine Street 900 & Grove Avenue 913");
        assert!(missing.shown.is_empty() && missing.more == 0);
    }
}
