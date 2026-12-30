//! The seeded generator of `generated-large`: a catalog of the size the brief assumes
//! (10,000 entities, 40,000 declared relations), shaped like a catalog and not like a uniform
//! random graph. The same [`Spec`] gives the same entities, byte for byte, on any machine:
//! the generator holds its own integer generator and draws nothing from the platform.
//!
//! The output is catalog entities in the format of `fixtures/backstage/<name>/entities.yaml`
//! (`fixtures/README.md`), so it goes through `target ingest --from-file` like any fixture.
//!
//! # The shape
//!
//! | Trait | How it is made |
//! |---|---|
//! | Systems grouped in domains | contiguous runs of systems share a domain; about one system in ten declares none |
//! | Owners | every system has an owning Group; its members mostly take it, some another team, a few none |
//! | Order | the Components, APIs and Resources are laid out system after system; a declaration made by the fill goes to an earlier position only, so the fill adds no cycle |
//! | Skewed fan-in | half of the targets are in the declaring system; the others lean towards the first systems (the platform), and a share goes to a small pool of shared Resources and APIs |
//! | A few small cycles | planted on purpose: runs of two or three adjacent service Components, closed by one declaration against the order |
//! | Self-consumption | the sole provider of the first API consumes it, and so does one of the two providers of the second |
//! | APIs with one, several and no provider | most have one; some two or three; some none |
//! | `library` components | about one Component in twelve; they declare and are declared like the others |
//! | Dangling relations | some `dependsOn` name a Component that does not exist |
//! | Several weak components | the last systems are satellites: nothing joins them to the others; and a few Components declare and receive no dependency at all |
//!
//! # What is counted
//!
//! `entities` counts the entities of the six ingested kinds. `relations` counts the
//! **declarations**: one per `owner`, `system` and `domain` field and per entry of
//! `dependsOn`, `providesApis` and `consumesApis`. The catalog derives from each a forward
//! relation and, when the target exists, the inverse: the `relations` arrays hold nearly
//! twice as many entries.

use std::collections::BTreeSet;
use std::fmt;

use serde_json::{Map, Value, json};

/// The seed of `generated-large`.
pub const DEFAULT_SEED: u64 = 20_261_229;
/// The number of entities of `generated-large` (brief §0).
pub const DEFAULT_ENTITIES: usize = 10_000;
/// The number of declared relations of `generated-large` (brief §0).
pub const DEFAULT_RELATIONS: usize = 40_000;
/// The fewest entities a catalog is generated with: below it the shape has no room.
pub const MIN_ENTITIES: usize = 200;

const NAMESPACE: &str = "default";

/// What to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    /// The seed of the generator.
    pub seed: u64,
    /// The number of entities.
    pub entities: usize,
    /// The number of declared relations.
    pub relations: usize,
}

impl Spec {
    /// `generated-large` itself: the default seed, 10,000 entities, 40,000 relations.
    #[must_use]
    pub const fn large() -> Self {
        Self {
            seed: DEFAULT_SEED,
            entities: DEFAULT_ENTITIES,
            relations: DEFAULT_RELATIONS,
        }
    }

    /// The same shape at another size: the default seed, `entities` entities and four
    /// declared relations per entity.
    #[must_use]
    pub const fn sized(entities: usize) -> Self {
        Self {
            seed: DEFAULT_SEED,
            entities,
            relations: entities * 4,
        }
    }
}

impl Default for Spec {
    fn default() -> Self {
        Self::large()
    }
}

/// Why a [`Spec`] cannot be generated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    /// Fewer entities than [`MIN_ENTITIES`].
    TooFewEntities {
        /// The number asked.
        entities: usize,
    },
    /// Fewer relations than the owners, systems, domains and providers alone declare.
    TooFewRelations {
        /// The number asked.
        relations: usize,
        /// The fewest this number of entities gives.
        minimum: usize,
    },
    /// More relations than the generator found room for.
    TooManyRelations {
        /// The number asked.
        relations: usize,
        /// The number reached.
        reached: usize,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewEntities { entities } => write!(
                formatter,
                "{entities} entities are too few: the generator needs at least {MIN_ENTITIES}"
            ),
            Self::TooFewRelations { relations, minimum } => write!(
                formatter,
                "{relations} relations are too few: this number of entities declares at least {minimum}"
            ),
            Self::TooManyRelations { relations, reached } => write!(
                formatter,
                "{relations} relations are too many: the generator found room for {reached}"
            ),
        }
    }
}

impl std::error::Error for SpecError {}

/// The kind of a generated entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A Group: an owner.
    Group,
    /// A Domain.
    Domain,
    /// A System.
    System,
    /// A Component.
    Component,
    /// An API.
    Api,
    /// A Resource.
    Resource,
}

impl Kind {
    /// The kind as the catalog writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Group => "Group",
            Self::Domain => "Domain",
            Self::System => "System",
            Self::Component => "Component",
            Self::Api => "API",
            Self::Resource => "Resource",
        }
    }

    /// The kind as a ref writes it.
    const fn in_ref(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Domain => "domain",
            Self::System => "system",
            Self::Component => "component",
            Self::Api => "api",
            Self::Resource => "resource",
        }
    }
}

/// One generated entity: what its author declared, and the relations the catalog derives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    /// The kind.
    pub kind: Kind,
    /// `metadata.name`.
    pub name: String,
    /// `spec.type`.
    pub spec_type: &'static str,
    /// `spec.owner`, a full ref.
    pub owner: Option<String>,
    /// `spec.system`, a bare name.
    pub system: Option<String>,
    /// `spec.domain`, a bare name.
    pub domain: Option<String>,
    /// `spec.dependsOn`, full refs, in order.
    pub depends_on: BTreeSet<String>,
    /// `spec.providesApis`, bare names, in order.
    pub provides_apis: BTreeSet<String>,
    /// `spec.consumesApis`, bare names, in order.
    pub consumes_apis: BTreeSet<String>,
    /// `spec.definition`, for an API that has one.
    pub definition: Option<String>,
    /// `relations`: type then target ref, in order, without duplicates.
    pub relations: BTreeSet<(&'static str, String)>,
}

impl Entity {
    pub(crate) fn new(kind: Kind, name: String, spec_type: &'static str) -> Self {
        Self {
            kind,
            name,
            spec_type,
            owner: None,
            system: None,
            domain: None,
            depends_on: BTreeSet::new(),
            provides_apis: BTreeSet::new(),
            consumes_apis: BTreeSet::new(),
            definition: None,
            relations: BTreeSet::new(),
        }
    }

    /// The ref of the entity: `kind:default/name`.
    #[must_use]
    pub fn entity_ref(&self) -> String {
        entity_ref(self.kind, &self.name)
    }

    /// Whether Components, APIs and Resources carry a lifecycle, as the fixtures do.
    const fn has_lifecycle(&self) -> bool {
        matches!(self.kind, Kind::Component | Kind::Api)
    }

    /// The entity as `GET /api/catalog/entities/by-query` returns it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut spec = Map::new();
        spec.insert("type".to_owned(), json!(self.spec_type));
        if self.has_lifecycle() {
            spec.insert("lifecycle".to_owned(), json!("production"));
        }
        let mut text = |key: &str, value: &Option<String>| {
            if let Some(value) = value {
                spec.insert(key.to_owned(), json!(value));
            }
        };
        text("owner", &self.owner);
        text("system", &self.system);
        text("domain", &self.domain);
        text("definition", &self.definition);
        let mut list = |key: &str, values: &BTreeSet<String>| {
            if !values.is_empty() {
                spec.insert(key.to_owned(), json!(values));
            }
        };
        list("dependsOn", &self.depends_on);
        list("providesApis", &self.provides_apis);
        list("consumesApis", &self.consumes_apis);
        let relations: Vec<Value> = self
            .relations
            .iter()
            .map(|(kind, target)| json!({"type": kind, "targetRef": target}))
            .collect();
        json!({
            "apiVersion": "backstage.io/v1alpha1",
            "kind": self.kind.name(),
            "metadata": {"name": self.name, "namespace": NAMESPACE},
            "spec": spec,
            "relations": relations,
        })
    }

    /// The entity as one YAML document of an `entities.yaml`, the `---` line included.
    pub(crate) fn write_yaml(&self, out: &mut String) {
        out.push_str("---\napiVersion: backstage.io/v1alpha1\nkind: ");
        out.push_str(self.kind.name());
        out.push_str("\nmetadata:\n  name: ");
        out.push_str(&self.name);
        out.push_str("\n  namespace: ");
        out.push_str(NAMESPACE);
        out.push_str("\nspec:\n  type: ");
        out.push_str(self.spec_type);
        out.push('\n');
        if self.has_lifecycle() {
            out.push_str("  lifecycle: production\n");
        }
        for (key, value) in [
            ("owner", &self.owner),
            ("system", &self.system),
            ("domain", &self.domain),
        ] {
            if let Some(value) = value {
                out.push_str(&format!("  {key}: {value}\n"));
            }
        }
        for (key, values) in [
            ("dependsOn", &self.depends_on),
            ("providesApis", &self.provides_apis),
            ("consumesApis", &self.consumes_apis),
        ] {
            if !values.is_empty() {
                out.push_str(&format!("  {key}:\n"));
                for value in values {
                    out.push_str(&format!("    - {value}\n"));
                }
            }
        }
        if let Some(definition) = &self.definition {
            out.push_str("  definition: |\n");
            for line in definition.lines() {
                out.push_str("    ");
                out.push_str(line);
                out.push('\n');
            }
        }
        if self.relations.is_empty() {
            out.push_str("relations: []\n");
        } else {
            out.push_str("relations:\n");
            for (kind, target) in &self.relations {
                out.push_str(&format!("  - type: {kind}\n    targetRef: {target}\n"));
            }
        }
    }
}

/// What the generator planted, by name: what a test holds the analysis to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Planted {
    /// The planted cycles: the refs of the members of each, in order. Each is a strongly
    /// connected component of D, and D has no other with two Components.
    pub cycles: Vec<Vec<String>>,
    /// The refs of the Components that consume an API they provide, in order.
    pub self_consumers: Vec<String>,
    /// The refs of the APIs with several declared providers, in order.
    pub multi_provider_apis: Vec<String>,
    /// The refs of the APIs with no declared provider, in order.
    pub apis_without_provider: Vec<String>,
    /// The refs of the Components of type `library`, in order.
    pub libraries: Vec<String>,
    /// The refs that are declared and do not exist, in order.
    pub dangling_targets: Vec<String>,
    /// The refs of the Components that declare and receive no dependency, in order.
    pub isolated: Vec<String>,
    /// The names of the satellite systems: no dependency joins one to any other system.
    pub satellite_systems: Vec<String>,
    /// The refs of the shared Resources and APIs the fill leans on, in order.
    pub shared: Vec<String>,
}

/// A generated catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// What it was generated from.
    pub spec: Spec,
    /// The entities: Groups, Domains, Systems, then the Components, APIs and Resources
    /// system after system.
    pub entities: Vec<Entity>,
    /// The number of declarations: equal to `spec.relations`.
    pub declared_relations: usize,
    /// What was planted.
    pub planted: Planted,
}

impl Generated {
    /// The entities as the catalog API returns them, in order.
    #[must_use]
    pub fn values(&self) -> Vec<Value> {
        self.entities.iter().map(Entity::to_value).collect()
    }

    /// The entities as the text of an `entities.yaml`: one YAML document each.
    #[must_use]
    pub fn to_yaml(&self) -> String {
        let mut out = format!(
            "# Fixture `generated-large`: seed {}, {} entities, {} declared relations.\n\
             # Generated by crates/target-fixtures; never edited, never committed. See fixtures/README.md.\n",
            self.spec.seed, self.spec.entities, self.spec.relations
        );
        for entity in &self.entities {
            entity.write_yaml(&mut out);
        }
        out
    }

    /// The number of entries of the `relations` arrays, the inverses included.
    #[must_use]
    pub fn relation_entries(&self) -> usize {
        self.entities
            .iter()
            .map(|entity| entity.relations.len())
            .sum()
    }
}

fn entity_ref(kind: Kind, name: &str) -> String {
    format!("{}:{NAMESPACE}/{name}", kind.in_ref())
}

/// `SplitMix64`: small, fast, and the same on every platform.
#[derive(Debug, Clone)]
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `bound`; 0 when `bound` is 0.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        usize::try_from(self.next() % (bound as u64)).unwrap_or(0)
    }

    /// Whether a draw out of 100 falls below `percent`.
    fn percent(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    /// A number below `bound` that leans towards 0: the product of two uniform draws.
    fn low(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let (a, b) = (self.below(bound) as u128, self.below(bound) as u128);
        usize::try_from(a * b / (bound as u128)).unwrap_or(0)
    }
}

/// The three declarations that make a dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Declaration {
    DependsOn,
    ProvidesApi,
    ConsumesApi,
}

/// A Component, an API or a Resource while the catalog is built: its place in the order.
#[derive(Debug, Clone, Copy)]
struct Slot {
    /// The index of the entity in the output.
    entity: usize,
    kind: Kind,
    system: usize,
    /// Declares and receives no dependency.
    isolated: bool,
    /// May not be a member of a planted cycle.
    reserved: bool,
    library: bool,
}

struct Builder {
    rng: Rng,
    entities: Vec<Entity>,
    /// The Components, APIs and Resources, in the order of the layout.
    slots: Vec<Slot>,
    /// The first slot of each system, and one past the last system.
    system_start: Vec<usize>,
    /// The first slot of the region of each system: 0 for the continent, the start of the
    /// system for a satellite.
    region_start: Vec<usize>,
    /// The slots of each kind, ascending.
    components: Vec<usize>,
    apis: Vec<usize>,
    resources: Vec<usize>,
    /// The providers of each API slot, by slot index; empty for the other slots.
    providers: Vec<Vec<usize>>,
    declared: BTreeSet<(usize, Declaration, usize)>,
    count: usize,
    planted: Planted,
}

/// Generates the catalog of `spec`.
///
/// # Errors
///
/// A [`SpecError`] when the numbers of the spec leave no room for the shape.
pub fn generate(spec: &Spec) -> Result<Generated, SpecError> {
    if spec.entities < MIN_ENTITIES {
        return Err(SpecError::TooFewEntities {
            entities: spec.entities,
        });
    }
    let mut builder = Builder {
        rng: Rng(spec.seed),
        entities: Vec::with_capacity(spec.entities),
        slots: Vec::new(),
        system_start: Vec::new(),
        region_start: Vec::new(),
        components: Vec::new(),
        apis: Vec::new(),
        resources: Vec::new(),
        providers: Vec::new(),
        declared: BTreeSet::new(),
        count: 0,
        planted: Planted::default(),
    };
    builder.lay_out(spec.entities);
    builder.provide_apis();
    builder.plant_self_consumption();
    builder.plant_cycles(spec.entities);
    builder.plant_dangling(spec.entities);
    if builder.count > spec.relations {
        return Err(SpecError::TooFewRelations {
            relations: spec.relations,
            minimum: builder.count,
        });
    }
    builder.fill(spec.entities, spec.relations);
    if builder.count != spec.relations {
        return Err(SpecError::TooManyRelations {
            relations: spec.relations,
            reached: builder.count,
        });
    }
    builder.planted.cycles.sort();
    builder.planted.self_consumers.sort();
    builder.planted.dangling_targets.sort();
    Ok(Generated {
        spec: *spec,
        declared_relations: builder.count,
        entities: builder.entities,
        planted: builder.planted,
    })
}

impl Builder {
    /// Adds the forward relation to the declaring entity and the inverse to the target.
    fn relate(&mut self, source: usize, forward: &'static str, back: &'static str, target: usize) {
        let (source_ref, target_ref) = (
            self.entities[source].entity_ref(),
            self.entities[target].entity_ref(),
        );
        self.entities[source]
            .relations
            .insert((forward, target_ref));
        self.entities[target].relations.insert((back, source_ref));
        self.count += 1;
    }

    fn own(&mut self, entity: usize, group: usize) {
        self.entities[entity].owner = Some(self.entities[group].entity_ref());
        self.relate(entity, "ownedBy", "ownerOf", group);
    }

    /// The Groups, Domains and Systems, then every Component, API and Resource in its system.
    fn lay_out(&mut self, total: usize) {
        let groups = (total / 160).max(3);
        let domains = (total / 500).max(1);
        let systems = (total / 33).max(4);
        let satellites = (systems / 40).clamp(2, 12);
        let continent = systems - satellites;

        for group in 0..groups {
            self.entities.push(Entity::new(
                Kind::Group,
                format!("team-{:03}", group + 1),
                "team",
            ));
        }
        let first_domain = self.entities.len();
        for domain in 0..domains {
            let entity = self.entities.len();
            self.entities.push(Entity::new(
                Kind::Domain,
                format!("domain-{:02}", domain + 1),
                "product-area",
            ));
            let group = self.rng.below(groups);
            self.own(entity, group);
        }
        let first_system = self.entities.len();
        let mut system_owner = Vec::with_capacity(systems);
        for system in 0..systems {
            let entity = self.entities.len();
            self.entities.push(Entity::new(
                Kind::System,
                format!("sys-{:04}", system + 1),
                "product",
            ));
            let group = self.rng.below(groups);
            self.own(entity, group);
            system_owner.push(group);
            // Contiguous systems share a domain; about one in ten declares none.
            if !self.rng.percent(10) {
                let domain = first_domain + system * domains / systems;
                self.entities[entity].domain = Some(self.entities[domain].name.clone());
                self.relate(entity, "partOf", "hasPart", domain);
            }
            if system >= continent {
                let name = self.entities[entity].name.clone();
                self.planted.satellite_systems.push(name);
            }
        }

        // The size of each system: four at least, the rest leaning towards the first ones.
        let rest = total - self.entities.len();
        let mut sizes = vec![4_usize; systems];
        for _ in 0..rest.saturating_sub(4 * systems) {
            let system = if self.rng.percent(50) {
                self.rng.low(systems)
            } else {
                self.rng.below(systems)
            };
            sizes[system] += 1;
        }

        let (mut component_serial, mut api_serial, mut resource_serial) = (0, 0, 0);
        for (system, &size) in sizes.iter().enumerate() {
            self.system_start.push(self.slots.len());
            self.region_start.push(if system < continent {
                0
            } else {
                self.slots.len()
            });
            let resources = (size * 12 / 100).max(1);
            for position in 0..size {
                // Resources first, then a Component, then Components and APIs mixed: an API
                // always has a Component of its system before it.
                let kind = if position < resources {
                    Kind::Resource
                } else if position > resources && self.rng.percent(22) {
                    Kind::Api
                } else {
                    Kind::Component
                };
                let mut slot = Slot {
                    entity: self.entities.len(),
                    kind,
                    system,
                    isolated: false,
                    reserved: false,
                    library: false,
                };
                let entity = match kind {
                    Kind::Resource => {
                        resource_serial += 1;
                        let (prefix, spec_type) = match self.rng.below(10) {
                            0..=5 => ("db", "database"),
                            6..=7 => ("queue", "queue"),
                            8 => ("cache", "cache"),
                            _ => ("bucket", "bucket"),
                        };
                        Entity::new(kind, format!("{prefix}-{resource_serial:05}"), spec_type)
                    }
                    Kind::Api => {
                        api_serial += 1;
                        self.api(api_serial)
                    }
                    _ => {
                        component_serial += 1;
                        let (prefix, spec_type) = match self.rng.below(100) {
                            0..=7 => ("lib", "library"),
                            8..=17 => ("web", "website"),
                            18..=24 => ("job", "worker"),
                            _ => ("svc", "service"),
                        };
                        slot.library = spec_type == "library";
                        // The first Component of a system is never isolated: an API of the
                        // system can always name it.
                        slot.isolated = position > resources && self.rng.percent(1);
                        Entity::new(kind, format!("{prefix}-{component_serial:05}"), spec_type)
                    }
                };
                let slot_index = self.slots.len();
                match kind {
                    Kind::Resource => self.resources.push(slot_index),
                    Kind::Api => self.apis.push(slot_index),
                    _ => self.components.push(slot_index),
                }
                if slot.library {
                    self.planted.libraries.push(entity.entity_ref());
                }
                if slot.isolated {
                    self.planted.isolated.push(entity.entity_ref());
                }
                self.entities.push(entity);
                self.slots.push(slot);
                self.providers.push(Vec::new());

                // Mostly the team of the system, sometimes another, now and then none.
                match self.rng.below(100) {
                    0..=2 => {}
                    3..=19 => {
                        let group = self.rng.below(groups);
                        self.own(slot.entity, group);
                    }
                    _ => self.own(slot.entity, system_owner[system]),
                }
                if !self.rng.percent(4) {
                    let system_entity = first_system + system;
                    self.entities[slot.entity].system =
                        Some(self.entities[system_entity].name.clone());
                    self.relate(slot.entity, "partOf", "hasPart", system_entity);
                }
            }
        }
        self.system_start.push(self.slots.len());
    }

    /// An API entity: most with an `OpenAPI` definition of one to four operations, some
    /// with a protobuf one, some with none.
    fn api(&mut self, serial: usize) -> Entity {
        let name = format!("api-{serial:05}");
        match self.rng.below(10) {
            0 => Entity::new(Kind::Api, name, "openapi"),
            1 => {
                let mut entity = Entity::new(Kind::Api, name, "grpc");
                entity.definition = Some(format!(
                    "syntax = \"proto3\";\npackage generated.api{serial}.v1;\n\
                     service Api{serial} {{\n  rpc Get (Request) returns (Reply);\n  rpc List (Request) returns (Reply);\n}}\n\
                     message Request {{}}\nmessage Reply {{}}\n"
                ));
                entity
            }
            _ => {
                let mut definition =
                    format!("openapi: 3.0.3\ninfo:\n  title: {name}\n  version: 1.0.0\npaths:\n");
                let operations = 1 + self.rng.below(4);
                for (path, method) in [
                    ("/items", "get"),
                    ("/items/{id}", "get"),
                    ("/orders", "post"),
                    ("/orders/{id}", "delete"),
                ]
                .iter()
                .take(operations)
                {
                    definition.push_str(&format!(
                        "  {path}:\n    {method}:\n      responses:\n        \"200\":\n          description: OK\n"
                    ));
                }
                let mut entity = Entity::new(Kind::Api, name, "openapi");
                entity.definition = Some(definition);
                entity
            }
        }
    }

    /// Whether the slot may be the source or the target of a declaration.
    fn open(&self, slot: usize) -> bool {
        !self.slots[slot].isolated
    }

    /// Declares one dependency. Says whether it was new.
    fn declare(&mut self, source: usize, declaration: Declaration, target: usize) -> bool {
        if source == target || !self.declared.insert((source, declaration, target)) {
            return false;
        }
        let (source_entity, target_entity) = (self.slots[source].entity, self.slots[target].entity);
        let target_name = self.entities[target_entity].name.clone();
        let target_ref = self.entities[target_entity].entity_ref();
        match declaration {
            Declaration::DependsOn => {
                self.entities[source_entity].depends_on.insert(target_ref);
                self.relate(source_entity, "dependsOn", "dependencyOf", target_entity);
            }
            Declaration::ProvidesApi => {
                self.entities[source_entity]
                    .provides_apis
                    .insert(target_name);
                self.relate(source_entity, "providesApi", "apiProvidedBy", target_entity);
                self.providers[target].push(source);
            }
            Declaration::ConsumesApi => {
                self.entities[source_entity]
                    .consumes_apis
                    .insert(target_name);
                self.relate(source_entity, "consumesApi", "apiConsumedBy", target_entity);
            }
        }
        true
    }

    /// The slots of `list` (ascending) inside `[from, to)`.
    fn within(list: &[usize], from: usize, to: usize) -> &[usize] {
        let low = list.partition_point(|&slot| slot < from);
        let high = list.partition_point(|&slot| slot < to);
        list.get(low..high).unwrap_or_default()
    }

    /// The providers of every API: none for a few, two or three for some, one for most, all
    /// taken among the earlier Components of its system. The first three APIs are fixed, so
    /// that every size has an API of each sort.
    fn provide_apis(&mut self) {
        for (serial, api) in self.apis.clone().into_iter().enumerate() {
            let system = self.slots[api].system;
            let candidates: Vec<usize> =
                Self::within(&self.components, self.system_start[system], api)
                    .iter()
                    .copied()
                    .filter(|&slot| self.open(slot))
                    .collect();
            let roll = self.rng.below(100);
            let wanted = match serial {
                0 => 1,
                1 => 2,
                2 => 0,
                _ => match roll {
                    0..=3 => 0,
                    4..=8 => 2,
                    9 => 3,
                    _ => 1,
                },
            };
            let api_ref = self.entities[self.slots[api].entity].entity_ref();
            let mut made = 0;
            for _ in 0..wanted * 4 {
                if made == wanted || candidates.is_empty() {
                    break;
                }
                let provider = candidates[self.rng.below(candidates.len())];
                if self.declare(provider, Declaration::ProvidesApi, api) {
                    made += 1;
                }
            }
            match made {
                0 => self.planted.apis_without_provider.push(api_ref),
                1 => {}
                _ => self.planted.multi_provider_apis.push(api_ref),
            }
        }
    }

    /// The last provider of each of the first two APIs consumes it: a sole provider, and
    /// one of several. No fill declaration leads back to it, so each stays a strongly
    /// connected component of one Component and its API.
    fn plant_self_consumption(&mut self) {
        for api in self.apis.clone().into_iter().take(2) {
            let Some(&consumer) = self.providers[api].iter().max() else {
                continue;
            };
            if self.declare(consumer, Declaration::ConsumesApi, api) {
                self.slots[consumer].reserved = true;
                let consumer_ref = self.entities[self.slots[consumer].entity].entity_ref();
                self.planted.self_consumers.push(consumer_ref);
            }
        }
    }

    /// The planted cycles: runs of two or three adjacent service Components, each requiring
    /// the one before it, the first requiring the last. Every other declaration goes to an
    /// earlier position, so nothing else can be on a path from the last to the first: the
    /// run is the whole strongly connected component.
    fn plant_cycles(&mut self, total: usize) {
        let wanted = (total / 1000).max(2);
        let systems = self.system_start.len() - 1;
        let mut system = 0;
        while self.planted.cycles.len() < wanted && system < systems {
            let length = 2 + self.planted.cycles.len() % 2;
            let (from, to) = (self.system_start[system], self.system_start[system + 1]);
            let run = (from..to.saturating_sub(length - 1)).find(|&first| {
                (first..first + length).all(|slot| {
                    let slot = self.slots[slot];
                    slot.kind == Kind::Component
                        && !slot.isolated
                        && !slot.reserved
                        && !slot.library
                })
            });
            if let Some(first) = run {
                let last = first + length - 1;
                for slot in first + 1..=last {
                    self.declare(slot, Declaration::DependsOn, slot - 1);
                }
                self.declare(first, Declaration::DependsOn, last);
                let mut members: Vec<String> = (first..=last)
                    .map(|slot| self.entities[self.slots[slot].entity].entity_ref())
                    .collect();
                members.sort();
                self.planted.cycles.push(members);
                // Spread over the catalog, the satellites included.
                system += (systems / wanted).max(1);
            } else {
                system += 1;
            }
        }
    }

    /// Some `dependsOn` to Components that do not exist.
    fn plant_dangling(&mut self, total: usize) {
        let wanted = (total / 500).max(2);
        for serial in 1..=wanted {
            let source = self.components[self.rng.below(self.components.len())];
            if !self.open(source) {
                continue;
            }
            let target = entity_ref(Kind::Component, &format!("missing-{serial:04}"));
            let entity = self.slots[source].entity;
            self.entities[entity].depends_on.insert(target.clone());
            self.entities[entity]
                .relations
                .insert(("dependsOn", target.clone()));
            self.count += 1;
            self.planted.dangling_targets.push(target);
        }
    }

    /// Declarations towards earlier positions, until the catalog declares `relations`.
    fn fill(&mut self, total: usize, relations: usize) {
        // The shared pool: the first Resources and APIs of the continent.
        let pool = (total / 500).max(2);
        let shared: Vec<usize> = self
            .resources
            .iter()
            .take(pool)
            .chain(self.apis.iter().skip(3).take(pool))
            .copied()
            .collect();
        self.planted.shared = shared
            .iter()
            .map(|&slot| self.entities[self.slots[slot].entity].entity_ref())
            .collect();
        self.planted.shared.sort();

        // A catalog with no room left misses every draw: give up after a long run of them.
        let mut misses = 0;
        while self.count < relations && misses < 20_000 {
            misses += 1;
            // Mostly a Component; now and then a Resource that requires another.
            let from_resource = self.rng.percent(3);
            let source = if from_resource {
                self.resources[self.rng.below(self.resources.len())]
            } else {
                self.components[self.rng.below(self.components.len())]
            };
            if !self.open(source) {
                continue;
            }
            let system = self.slots[source].system;
            let (wanted, declaration) = match self.rng.below(100) {
                _ if from_resource => (Kind::Resource, Declaration::DependsOn),
                0 => (Kind::Api, Declaration::DependsOn),
                1..=34 => (Kind::Api, Declaration::ConsumesApi),
                35..=59 => (Kind::Resource, Declaration::DependsOn),
                _ => (Kind::Component, Declaration::DependsOn),
            };
            let list = match wanted {
                Kind::Api => &self.apis,
                Kind::Resource => &self.resources,
                _ => &self.components,
            };
            let place = self.rng.below(100);
            let in_region = self.region_start[system] == 0;
            let target = if place < 50 {
                // The declaring system.
                let near = Self::within(list, self.system_start[system], source);
                near.get(self.rng.below(near.len())).copied()
            } else if place < 65 && in_region && !from_resource {
                // The shared pool, whatever kind was drawn.
                let candidate = shared[self.rng.low(shared.len())];
                (candidate < source).then_some(candidate)
            } else {
                // Any earlier position of the region, leaning towards the first systems.
                let lower = Self::within(list, self.region_start[system], source);
                lower.get(self.rng.low(lower.len())).copied()
            };
            let Some(target) = target else {
                continue;
            };
            if !self.open(target) || self.providers[target].contains(&source) {
                continue;
            }
            let declaration = match self.slots[target].kind {
                Kind::Api if declaration == Declaration::DependsOn && wanted != Kind::Api => {
                    Declaration::ConsumesApi
                }
                Kind::Api => declaration,
                _ => Declaration::DependsOn,
            };
            if self.declare(source, declaration, target) {
                misses = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Generated {
        generate(&Spec::sized(400)).expect("400 entities are generated")
    }

    #[test]
    fn the_same_spec_gives_the_same_bytes() {
        assert_eq!(small().to_yaml(), small().to_yaml());
        assert_eq!(small(), small());
    }

    #[test]
    fn another_seed_gives_another_catalog() {
        let other = generate(&Spec {
            seed: DEFAULT_SEED + 1,
            ..Spec::sized(400)
        })
        .expect("generated");
        assert_ne!(small().to_yaml(), other.to_yaml());
    }

    #[test]
    fn the_counts_are_those_asked() {
        for spec in [Spec::sized(MIN_ENTITIES), Spec::sized(400), Spec::large()] {
            let generated = generate(&spec).expect("generated");
            assert_eq!(generated.entities.len(), spec.entities);
            assert_eq!(generated.declared_relations, spec.relations);
            let declared: usize = generated
                .entities
                .iter()
                .map(|entity| {
                    usize::from(entity.owner.is_some())
                        + usize::from(entity.system.is_some())
                        + usize::from(entity.domain.is_some())
                        + entity.depends_on.len()
                        + entity.provides_apis.len()
                        + entity.consumes_apis.len()
                })
                .sum();
            assert_eq!(declared, spec.relations);
            let refs: BTreeSet<String> =
                generated.entities.iter().map(Entity::entity_ref).collect();
            assert_eq!(refs.len(), spec.entities, "the refs are unique");
        }
    }

    #[test]
    fn every_relation_has_its_inverse_unless_its_target_is_dangling() {
        let generated = small();
        let all: BTreeSet<(String, &str, String)> = generated
            .entities
            .iter()
            .flat_map(|entity| {
                entity
                    .relations
                    .iter()
                    .map(|(kind, target)| (entity.entity_ref(), *kind, target.clone()))
            })
            .collect();
        let refs: BTreeSet<String> = generated.entities.iter().map(Entity::entity_ref).collect();
        let inverse = |kind: &str| match kind {
            "ownedBy" => "ownerOf",
            "ownerOf" => "ownedBy",
            "partOf" => "hasPart",
            "hasPart" => "partOf",
            "dependsOn" => "dependencyOf",
            "dependencyOf" => "dependsOn",
            "providesApi" => "apiProvidedBy",
            "apiProvidedBy" => "providesApi",
            "consumesApi" => "apiConsumedBy",
            "apiConsumedBy" => "consumesApi",
            other => panic!("unexpected relation type {other}"),
        };
        let mut dangling = BTreeSet::new();
        for (source, kind, target) in &all {
            if refs.contains(target) {
                assert!(
                    all.contains(&(target.clone(), inverse(kind), source.clone())),
                    "{source} {kind} {target} has no inverse"
                );
            } else {
                dangling.insert(target.clone());
            }
        }
        let planted: BTreeSet<String> =
            generated.planted.dangling_targets.iter().cloned().collect();
        assert_eq!(dangling, planted);
        assert!(!dangling.is_empty());
    }

    #[test]
    fn every_size_has_the_shape() {
        for spec in [Spec::sized(MIN_ENTITIES), Spec::sized(400), Spec::large()] {
            let planted = generate(&spec).expect("generated").planted;
            assert!(planted.cycles.len() >= 2, "{spec:?}");
            assert!(planted.cycles.iter().all(|cycle| cycle.len() <= 3));
            assert_eq!(planted.self_consumers.len(), 2, "{spec:?}");
            assert!(!planted.multi_provider_apis.is_empty(), "{spec:?}");
            assert!(!planted.apis_without_provider.is_empty(), "{spec:?}");
            assert!(!planted.libraries.is_empty(), "{spec:?}");
            assert!(!planted.dangling_targets.is_empty(), "{spec:?}");
            assert!(planted.satellite_systems.len() >= 2, "{spec:?}");
            assert!(!planted.shared.is_empty(), "{spec:?}");
        }
    }

    #[test]
    fn the_yaml_and_the_values_hold_the_same_entities() {
        let generated = small();
        let yaml = generated.to_yaml();
        assert_eq!(yaml.matches("\n---\n").count(), generated.entities.len());
        for entity in &generated.entities {
            assert!(yaml.contains(&format!("\n  name: {}\n", entity.name)));
        }
    }

    #[test]
    fn a_spec_without_room_is_refused() {
        assert_eq!(
            generate(&Spec::sized(MIN_ENTITIES - 1)),
            Err(SpecError::TooFewEntities {
                entities: MIN_ENTITIES - 1
            })
        );
        assert!(matches!(
            generate(&Spec {
                relations: 10,
                ..Spec::sized(400)
            }),
            Err(SpecError::TooFewRelations { .. })
        ));
        assert!(matches!(
            generate(&Spec {
                relations: 4_000_000,
                ..Spec::sized(400)
            }),
            Err(SpecError::TooManyRelations { .. })
        ));
    }
}
