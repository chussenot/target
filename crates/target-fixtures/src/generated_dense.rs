//! The seeded generator of `generated-dense`: the catalog the benchmark measures the
//! analysis on where it costs the most. It has the size of `generated-large` and another
//! shape, the one of the graph engine study (`docs/explanation/studies/graph-engine.md`, 10k/40k, a
//! cycle of the order of 1,500 nodes; the study's generator got it at `back` 0.01, this one
//! at 20 per thousand): every one of its 10,000 Components, APIs and Resources is in the dependency
//! projection, its 40,000 dependency declarations are 40,000 edges of D, and a share of the
//! API consumption goes against the order of the call stack, which closes one large cycle.
//!
//! `generated-large` is shaped like a catalog (libraries, satellites, dangling relations,
//! findings of every kind) and is nearly acyclic: half of its declarations are owners and
//! systems, and a blast radius there is small. This one is not a likely catalog. It is the
//! case where a blast radius per node and betweenness are expensive.
//!
//! The same [`Spec`] gives the same entities, byte for byte, on any machine.
//!
//! # The shape
//!
//! | Trait | How it is made |
//! |---|---|
//! | Kinds | 45 % Components (`service`), 30 % APIs, 25 % Resources, all in D; no `library` |
//! | Call stack | the Components are in an order; a Component depends on Components after it and consumes APIs provided after it |
//! | Providers | every API has one provider, the Components taking turns |
//! | Hubs | a target is drawn with a cubic skew towards the end of the order: a few are required by very many |
//! | A large cycle | `back_per_mille` of the API consumptions name any API, also one provided before the consumer |
//! | Two classes on one pair | one declaration in a hundred is a `dependsOn` on an API the Component already consumes |
//! | Attributes | every entity has an owner and a system, every system a domain: they are counted, and create no path |
//!
//! # What is counted
//!
//! `entities` counts the Components, APIs and Resources. The Groups, Systems and Domains
//! come on top. `dependencies` counts the entries of `dependsOn`, `providesApis` and
//! `consumesApis`: each is one edge of D. The owners, systems and domains come on top.

use std::collections::BTreeSet;
use std::fmt;

use crate::generated_large::{DEFAULT_SEED, Entity, Kind, Rng};

/// The fewest entities a catalog is generated with.
pub const MIN_ENTITIES: usize = 100;

/// What to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    /// The seed of the generator.
    pub seed: u64,
    /// The number of Components, APIs and Resources.
    pub entities: usize,
    /// The number of dependency declarations: the edges of D.
    pub dependencies: usize,
    /// How many API consumptions in a thousand may name any API.
    pub back_per_mille: usize,
}

impl Spec {
    /// `generated-dense` itself: the seed of `generated-large`, 10,000 entities, 40,000
    /// dependency declarations, ten consumptions in a thousand against the order.
    #[must_use]
    pub const fn large() -> Self {
        Self::sized(10_000)
    }

    /// The same shape at another size: four dependency declarations per entity.
    #[must_use]
    pub const fn sized(entities: usize) -> Self {
        Self {
            seed: DEFAULT_SEED,
            entities,
            dependencies: entities * 4,
            back_per_mille: 20,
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
    /// Fewer dependencies than the providers alone declare.
    TooFewDependencies {
        /// The number asked.
        dependencies: usize,
        /// The fewest this number of entities gives.
        minimum: usize,
    },
    /// More dependencies than the generator found room for.
    TooManyDependencies {
        /// The number asked.
        dependencies: usize,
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
            Self::TooFewDependencies {
                dependencies,
                minimum,
            } => write!(
                formatter,
                "{dependencies} dependencies are too few: this number of entities declares at least {minimum}"
            ),
            Self::TooManyDependencies {
                dependencies,
                reached,
            } => write!(
                formatter,
                "{dependencies} dependencies are too many: the generator found room for {reached}"
            ),
        }
    }
}

impl std::error::Error for SpecError {}

/// A generated catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// What was asked.
    pub spec: Spec,
    /// The entities, in the order of the file: Groups, Domains, Systems, then the
    /// Components, the APIs and the Resources.
    pub entities: Vec<Entity>,
    /// The number of declared relations, the owners, systems and domains included.
    pub declared_relations: usize,
}

impl Generated {
    /// The catalog as an `entities.yaml`.
    #[must_use]
    pub fn to_yaml(&self) -> String {
        let mut out = format!(
            "# Fixture `generated-dense`: seed {}, {} Components, APIs and Resources, {} dependency declarations.\n\
             # Generated by crates/target-fixtures; never edited, never committed. See fixtures/README.md.\n",
            self.spec.seed, self.spec.entities, self.spec.dependencies
        );
        for entity in &self.entities {
            entity.write_yaml(&mut out);
        }
        out
    }

    /// The number of entries of the `relations` arrays.
    #[must_use]
    pub fn relation_entries(&self) -> usize {
        self.entities
            .iter()
            .map(|entity| entity.relations.len())
            .sum()
    }
}

/// The kind of a dependency declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Declaration {
    DependsOn,
    ProvidesApi,
    ConsumesApi,
}

struct Builder {
    rng: Rng,
    entities: Vec<Entity>,
    /// The positions, in `entities`, of the Components, of the APIs and of the Resources.
    components: Vec<usize>,
    apis: Vec<usize>,
    resources: Vec<usize>,
    declared: BTreeSet<(usize, Declaration, usize)>,
    /// The API consumptions made, to draw the pairs that get a second class from.
    consumptions: Vec<(usize, usize)>,
    dependencies: usize,
    relations: usize,
}

impl Builder {
    /// A relation and its inverse, as the catalog derives them.
    fn relate(&mut self, source: usize, forward: &'static str, back: &'static str, target: usize) {
        let (source_ref, target_ref) = (
            self.entities[source].entity_ref(),
            self.entities[target].entity_ref(),
        );
        self.entities[source]
            .relations
            .insert((forward, target_ref));
        self.entities[target].relations.insert((back, source_ref));
        self.relations += 1;
    }

    /// Declares a dependency between two entities, by their positions. Says whether it was
    /// new.
    fn declare(&mut self, source: usize, declaration: Declaration, target: usize) -> bool {
        if source == target || !self.declared.insert((source, declaration, target)) {
            return false;
        }
        let target_name = self.entities[target].name.clone();
        let target_ref = self.entities[target].entity_ref();
        match declaration {
            Declaration::DependsOn => {
                self.entities[source].depends_on.insert(target_ref);
                self.relate(source, "dependsOn", "dependencyOf", target);
            }
            Declaration::ProvidesApi => {
                self.entities[source].provides_apis.insert(target_name);
                self.relate(source, "providesApi", "apiProvidedBy", target);
            }
            Declaration::ConsumesApi => {
                self.entities[source].consumes_apis.insert(target_name);
                self.relate(source, "consumesApi", "apiConsumedBy", target);
                self.consumptions.push((source, target));
            }
        }
        self.dependencies += 1;
        true
    }

    /// A position below `length`, with a cubic skew towards zero.
    fn skewed(&mut self, length: usize) -> usize {
        let draw = u128::from(self.rng.next() >> 44);
        usize::try_from((draw * draw * draw * length as u128) >> 60).unwrap_or(0)
    }

    /// The Groups, Domains and Systems, then the Components, APIs and Resources with their
    /// owner and system.
    fn lay_out(&mut self, total: usize) {
        let groups = (total / 160).max(3);
        let domains = (total / 500).max(1);
        let systems = (total / 33).max(4);
        for group in 0..groups {
            self.entities.push(Entity::new(
                Kind::Group,
                format!("team-{:03}", group + 1),
                "team",
            ));
        }
        for domain in 0..domains {
            let entity = self.entities.len();
            self.entities.push(Entity::new(
                Kind::Domain,
                format!("domain-{:02}", domain + 1),
                "product-area",
            ));
            self.own(entity, domain % groups);
        }
        let first_system = self.entities.len();
        for system in 0..systems {
            let entity = self.entities.len();
            self.entities.push(Entity::new(
                Kind::System,
                format!("sys-{:04}", system + 1),
                "product",
            ));
            self.own(entity, system % groups);
            let domain = groups + system * domains / systems;
            self.entities[entity].domain = Some(self.entities[domain].name.clone());
            self.relate(entity, "partOf", "hasPart", domain);
        }

        let components = total * 45 / 100;
        let apis = total * 30 / 100;
        let resources = total - components - apis;
        for (kind, count, prefix, spec_type) in [
            (Kind::Component, components, "svc", "service"),
            (Kind::Api, apis, "api", "openapi"),
            (Kind::Resource, resources, "db", "database"),
        ] {
            for serial in 0..count {
                let entity = self.entities.len();
                self.entities.push(Entity::new(
                    kind,
                    format!("{prefix}-{:05}", serial + 1),
                    spec_type,
                ));
                match kind {
                    Kind::Component => self.components.push(entity),
                    Kind::Api => self.apis.push(entity),
                    _ => self.resources.push(entity),
                }
                // Contiguous runs of each kind share a system, and the team of the system.
                let system = serial * systems / count;
                self.own(entity, system % groups);
                let system_entity = first_system + system;
                self.entities[entity].system = Some(self.entities[system_entity].name.clone());
                self.relate(entity, "partOf", "hasPart", system_entity);
            }
        }
    }

    fn own(&mut self, entity: usize, group: usize) {
        self.entities[entity].owner = Some(self.entities[group].entity_ref());
        self.relate(entity, "ownedBy", "ownerOf", group);
    }

    /// Every API gets one provider: the Components take turns, in order.
    fn provide_apis(&mut self) {
        let (components, apis) = (self.components.len(), self.apis.len());
        for api in 0..apis {
            let provider = self.components[api * components / apis];
            self.declare(provider, Declaration::ProvidesApi, self.apis[api]);
        }
    }

    /// The dependencies, until `wanted` of them are declared or no room is found.
    fn fill(&mut self, wanted: usize, back_per_mille: usize) {
        let (components, apis, resources) =
            (self.components.len(), self.apis.len(), self.resources.len());
        let mut misses = 0;
        while self.dependencies < wanted && misses < 20_000 {
            misses += 1;
            let position = self.rng.below(components);
            let source = self.components[position];
            let made = match self.rng.below(100) {
                0..=49 => {
                    // An API: any one for a share of the draws, else one provided later in
                    // the order.
                    let api = if self.rng.below(1000) < back_per_mille {
                        self.rng.below(apis)
                    } else {
                        let first = position * apis / components + 2;
                        if first >= apis {
                            continue;
                        }
                        apis - 1 - self.skewed(apis - first)
                    };
                    self.declare(source, Declaration::ConsumesApi, self.apis[api])
                }
                50..=74 => {
                    let resource = self.skewed(resources);
                    self.declare(source, Declaration::DependsOn, self.resources[resource])
                }
                75..=98 => {
                    if position + 1 >= components {
                        continue;
                    }
                    let later = components - 1 - self.skewed(components - position - 1);
                    self.declare(source, Declaration::DependsOn, self.components[later])
                }
                _ => {
                    // A second class on a pair that has one: `dependsOn` beside `consumesApi`.
                    if self.consumptions.is_empty() {
                        continue;
                    }
                    let (consumer, api) =
                        self.consumptions[self.rng.below(self.consumptions.len())];
                    self.declare(consumer, Declaration::DependsOn, api)
                }
            };
            if made {
                misses = 0;
            }
        }
    }
}

/// Generates the catalog of `spec`.
///
/// # Errors
///
/// [`SpecError`] when the numbers of the spec cannot be met.
pub fn generate(spec: &Spec) -> Result<Generated, SpecError> {
    if spec.entities < MIN_ENTITIES {
        return Err(SpecError::TooFewEntities {
            entities: spec.entities,
        });
    }
    let mut builder = Builder {
        rng: Rng(spec.seed),
        entities: Vec::new(),
        components: Vec::new(),
        apis: Vec::new(),
        resources: Vec::new(),
        declared: BTreeSet::new(),
        consumptions: Vec::new(),
        dependencies: 0,
        relations: 0,
    };
    builder.lay_out(spec.entities);
    builder.provide_apis();
    if builder.dependencies > spec.dependencies {
        return Err(SpecError::TooFewDependencies {
            dependencies: spec.dependencies,
            minimum: builder.dependencies,
        });
    }
    builder.fill(spec.dependencies, spec.back_per_mille);
    if builder.dependencies != spec.dependencies {
        return Err(SpecError::TooManyDependencies {
            dependencies: spec.dependencies,
            reached: builder.dependencies,
        });
    }
    Ok(Generated {
        spec: *spec,
        entities: builder.entities,
        declared_relations: builder.relations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Generated {
        generate(&Spec::sized(400)).expect("400 entities are generated")
    }

    fn of_kind(generated: &Generated, kind: Kind) -> Vec<&Entity> {
        generated
            .entities
            .iter()
            .filter(|entity| entity.kind == kind)
            .collect()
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
    fn the_counts_are_the_ones_asked() {
        for spec in [Spec::sized(400), Spec::large()] {
            let generated = generate(&spec).expect("generated");
            let (components, apis, resources) = (
                of_kind(&generated, Kind::Component),
                of_kind(&generated, Kind::Api),
                of_kind(&generated, Kind::Resource),
            );
            assert_eq!(
                components.len() + apis.len() + resources.len(),
                spec.entities
            );
            assert_eq!(components.len(), spec.entities * 45 / 100);
            assert_eq!(apis.len(), spec.entities * 30 / 100);
            let dependencies: usize = generated
                .entities
                .iter()
                .map(|entity| {
                    entity.depends_on.len()
                        + entity.provides_apis.len()
                        + entity.consumes_apis.len()
                })
                .sum();
            assert_eq!(dependencies, spec.dependencies);
            // On top: one owner and one system or domain for each entity but the Groups.
            let groups = of_kind(&generated, Kind::Group).len();
            let attributes =
                2 * (generated.entities.len() - groups) - of_kind(&generated, Kind::Domain).len();
            assert_eq!(generated.declared_relations, dependencies + attributes);
            // Every declaration is a relation and its inverse.
            assert_eq!(
                generated.relation_entries(),
                2 * generated.declared_relations
            );
        }
    }

    #[test]
    fn every_api_has_one_provider_and_no_component_is_a_library() {
        let generated = small();
        for api in of_kind(&generated, Kind::Api) {
            let providers = api
                .relations
                .iter()
                .filter(|(kind, _)| *kind == "apiProvidedBy")
                .count();
            assert_eq!(providers, 1, "{}", api.name);
        }
        assert!(
            of_kind(&generated, Kind::Component)
                .iter()
                .all(|component| component.spec_type == "service")
        );
    }

    #[test]
    fn a_consumption_goes_against_the_order_only_when_the_spec_allows_it() {
        // An API provided before its consumer in the order of the Components.
        let against = |generated: &Generated| {
            let components = of_kind(generated, Kind::Component);
            let position = |name: &str| components.iter().position(|c| c.name == name);
            let provider_of = |api: &str| {
                components
                    .iter()
                    .position(|component| component.provides_apis.contains(api))
            };
            components
                .iter()
                .flat_map(|consumer| {
                    consumer
                        .consumes_apis
                        .iter()
                        .map(|api| (position(&consumer.name), provider_of(api)))
                        .collect::<Vec<_>>()
                })
                .filter(|(consumer, provider)| provider < consumer)
                .count()
        };
        let none = generate(&Spec {
            back_per_mille: 0,
            ..Spec::sized(400)
        })
        .expect("generated");
        assert_eq!(against(&none), 0);
        let many = generate(&Spec {
            back_per_mille: 500,
            ..Spec::sized(400)
        })
        .expect("generated");
        assert!(against(&many) > 0);
    }

    #[test]
    fn a_spec_that_cannot_be_met_is_refused() {
        assert_eq!(
            generate(&Spec::sized(MIN_ENTITIES - 1)),
            Err(SpecError::TooFewEntities {
                entities: MIN_ENTITIES - 1
            })
        );
        assert!(matches!(
            generate(&Spec {
                dependencies: 10,
                ..Spec::sized(400)
            }),
            Err(SpecError::TooFewDependencies { minimum: 120, .. })
        ));
        assert!(matches!(
            generate(&Spec {
                dependencies: 400 * 400,
                ..Spec::sized(400)
            }),
            Err(SpecError::TooManyDependencies { .. })
        ));
    }
}
