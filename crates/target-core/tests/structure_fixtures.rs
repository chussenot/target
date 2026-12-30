//! The scenarios of spec `graph-analytics` on dependency depth, cycles, islands,
//! articulation points and bridges, on the fixture entity files and on the `analysis` key
//! of their `expected.json`. One test per scenario, named after it, in a module named after
//! its requirement.
//!
//! The `cycle-member` and `cluster-coupling` labels of these scenarios, and every wording,
//! arrive with the bead that writes them.

mod common;

use serde_json::{Value, json};
use target_core::config::AnalysisConfig;
use target_core::metrics::structure::{Depth, Structure};
use target_core::model::{Content, EdgeClass};
use target_core::projection::{NodeIx, Projection};

use common::{SHAPE_FIXTURES, api, component, components, content, expected, resource};

/// The projection of a content and its shape.
struct Analysed {
    projection: Projection,
    structure: Structure,
}

/// An articulation point or a bridge: the ids of its nodes, its pieces and `separated`.
type Cut = (Vec<String>, Vec<usize>, usize);

impl Analysed {
    fn of(content: &Content) -> Self {
        let projection = Projection::build(content, &AnalysisConfig::default())
            .unwrap_or_else(|error| panic!("{error}"));
        let structure = Structure::compute(&projection);
        Self {
            projection,
            structure,
        }
    }

    fn fixture(fixture: &str) -> Self {
        Self::of(&content(fixture))
    }

    fn ix(&self, id: &str) -> NodeIx {
        self.projection
            .index_of(id)
            .unwrap_or_else(|| panic!("{id} is a node of the projection"))
    }

    fn id(&self, ix: NodeIx) -> &str {
        &self.projection.node(ix).id
    }

    fn ids(&self, nodes: &[NodeIx]) -> Vec<String> {
        nodes.iter().map(|&ix| self.id(ix).to_owned()).collect()
    }

    /// `above` and `below` of a node.
    fn depth(&self, id: &str) -> (usize, usize) {
        let Depth { above, below } = self
            .structure
            .depth(self.ix(id))
            .unwrap_or_else(|| panic!("{id} is unmasked"));
        (above, below)
    }

    fn cycles(&self) -> Vec<Vec<String>> {
        self.structure
            .cycles()
            .iter()
            .map(|cycle| self.ids(&cycle.members))
            .collect()
    }

    fn islands(&self) -> Vec<Vec<String>> {
        self.structure
            .islands()
            .iter()
            .map(|island| self.ids(&island.members))
            .collect()
    }

    /// The articulation points, those of the island of the fixtures left out.
    fn shape_points(&self) -> Vec<Cut> {
        self.structure
            .articulation_points()
            .iter()
            .map(|point| {
                (
                    self.ids(&[point.node]),
                    point.pieces.clone(),
                    point.separated,
                )
            })
            .filter(|(ids, _, _)| of_the_shape(ids))
            .collect()
    }

    /// The bridges, those of the island of the fixtures left out.
    fn shape_bridges(&self) -> Vec<Cut> {
        self.structure
            .bridges()
            .iter()
            .map(|bridge| {
                let link = self.projection.link(bridge.link);
                (
                    self.ids(&[link.a, link.b]),
                    bridge.pieces.to_vec(),
                    bridge.separated,
                )
            })
            .filter(|(ids, _, _)| of_the_shape(ids))
            .collect()
    }

    // The shape as `expected.json` writes it.

    fn cycles_json(&self) -> Value {
        self.structure
            .cycles()
            .iter()
            .map(|cycle| {
                json!({
                    "members": self.ids(&cycle.members),
                    "throughMultiProviderApi": cycle.through_multi_provider_api,
                })
            })
            .collect()
    }

    fn not_reported_json(&self) -> Value {
        self.structure
            .self_consumptions()
            .iter()
            .map(|members| json!(self.ids(members)))
            .collect()
    }

    fn islands_json(&self) -> Value {
        self.structure
            .islands()
            .iter()
            .map(|island| json!({"size": island.members.len(), "members": self.ids(&island.members)}))
            .collect()
    }

    fn points_json(&self) -> Value {
        self.structure
            .articulation_points()
            .iter()
            .map(|point| {
                json!({
                    "id": self.id(point.node),
                    "pieces": point.pieces,
                    "separated": point.separated,
                    "masked": self.projection.is_masked(point.node),
                })
            })
            .collect()
    }

    fn bridges_json(&self) -> Value {
        self.structure
            .bridges()
            .iter()
            .map(|bridge| {
                let link = self.projection.link(bridge.link);
                json!({
                    "nodes": self.ids(&[link.a, link.b]),
                    "pieces": bridge.pieces,
                    "separated": bridge.separated,
                    "edgeIds": self.projection.link_edge_ids(bridge.link),
                    "masked": self.projection.is_masked(link.a) || self.projection.is_masked(link.b),
                })
            })
            .collect()
    }
}

/// Whether none of `ids` is an entity of the island every fixture carries.
fn of_the_shape(ids: &[String]) -> bool {
    ids.iter().all(|id| !id.contains("/extra-"))
}

fn edge_id(source: &str, class: &str, target: &str) -> String {
    format!("{source} {class} {target}")
}

// ---------------------------------------------------------------------------------------
// Every shape fixture against its hand-computed expectations
// ---------------------------------------------------------------------------------------

#[test]
fn the_shape_is_the_one_expected_json_records() {
    for fixture in SHAPE_FIXTURES {
        let expected = expected(fixture);
        let analysis = &expected["analysis"];
        let analysed = Analysed::fixture(fixture);

        let recorded = analysis["nodes"]
            .as_object()
            .unwrap_or_else(|| panic!("{fixture}: analysis.nodes"));
        let mut unmasked = 0;
        for ix in analysed.projection.node_indices() {
            let id = analysed.id(ix);
            match analysed.structure.depth(ix) {
                Some(depth) => {
                    unmasked += 1;
                    assert_eq!(
                        json!({"above": depth.above, "below": depth.below}),
                        recorded[id]["depth"],
                        "{fixture}: depth of {id}"
                    );
                }
                None => assert!(!recorded.contains_key(id), "{fixture}: {id} is masked"),
            }
        }
        assert_eq!(unmasked, recorded.len(), "{fixture}");

        assert_eq!(
            analysed.cycles_json(),
            analysis["cycles"],
            "{fixture}: cycles"
        );
        assert_eq!(
            analysed.not_reported_json(),
            analysis["notReportedAsCycle"],
            "{fixture}: not reported as a cycle"
        );
        assert_eq!(
            analysed.islands_json(),
            analysis["islands"],
            "{fixture}: islands"
        );
        assert_eq!(
            analysed.points_json(),
            analysis["articulationPoints"],
            "{fixture}: articulation points"
        );
        assert_eq!(
            analysed.bridges_json(),
            analysis["bridges"],
            "{fixture}: bridges"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirements "Dependency projection D" and "Coupling projection U" (what their scenarios
// say about the shape)
// ---------------------------------------------------------------------------------------

mod projections {
    use super::*;

    #[test]
    fn ownership_and_containment_create_no_path() {
        for fixture in SHAPE_FIXTURES
            .into_iter()
            .chain(["relation-edge-cases", "api-definitions"])
        {
            let content = content(fixture);
            let mut stripped = content.clone();
            stripped.edges.retain(|edge| {
                !matches!(edge.class, EdgeClass::Containment | EdgeClass::Ownership)
            });
            assert!(stripped.edges.len() < content.edges.len(), "{fixture}");
            assert_eq!(
                Analysed::of(&content).structure,
                Analysed::of(&stripped).structure,
                "{fixture}"
            );
        }

        // `solo` of `disconnected` has the owner and the system of `a1`: it is an island of
        // its own all the same.
        let analysed = Analysed::fixture("disconnected");
        assert!(analysed.islands().contains(&vec![component("solo")]));
    }

    #[test]
    fn parallel_edges_merge_in_u() {
        let analysed = Analysed::fixture("relation-edge-cases");
        let (checkout, payments) = (component("checkout"), api("payments-api"));
        let bridge = analysed
            .structure
            .bridges()
            .iter()
            .find(|bridge| {
                let link = analysed.projection.link(bridge.link);
                analysed.ids(&[link.a, link.b]) == [payments.clone(), checkout.clone()]
            })
            .expect("the pair is reported as a bridge");
        // One edge of U, with both D edges of the pair.
        assert_eq!(
            analysed.projection.link_edge_ids(bridge.link),
            [
                edge_id(&checkout, "api-consumption", &payments),
                edge_id(&checkout, "technical", &payments),
            ]
        );
        assert_eq!(bridge.separated, 1);
    }

    #[test]
    fn shared_database_is_not_an_articulation_point() {
        let analysed = Analysed::fixture("shared-database");
        assert!(analysed.shape_points().is_empty());
        assert!(analysed.shape_bridges().is_empty());
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency depth
// ---------------------------------------------------------------------------------------

mod dependency_depth {
    use super::*;

    #[test]
    fn linear_chain() {
        let analysed = Analysed::fixture("linear-chain");
        assert_eq!(analysed.depth(&component("a")), (0, 3));
        assert_eq!(analysed.depth(&component("b")), (1, 2));
        assert_eq!(analysed.depth(&component("c")), (2, 1));
        assert_eq!(analysed.depth(&component("d")), (3, 0));
    }

    #[test]
    fn longest_chain_wins_over_shortest() {
        let analysed = Analysed::fixture("multi-path");
        assert_eq!(analysed.depth(&component("s")).1, 3);
        assert_eq!(analysed.depth(&component("t")).0, 3);
        assert_eq!(analysed.depth(&component("m")), (1, 1));
    }

    #[test]
    fn cycle_is_one_step() {
        let analysed = Analysed::fixture("cycle");
        assert_eq!(analysed.depth(&component("in")), (0, 2));
        for member in ["x", "y", "z"] {
            assert_eq!(analysed.depth(&component(member)), (1, 1), "{member}");
        }
        assert_eq!(analysed.depth(&component("out")), (2, 0));
    }

    #[test]
    fn hop_through_a_library_counts() {
        let analysed = Analysed::fixture("library-pass-through");
        assert_eq!(analysed.depth(&component("svc")), (1, 2));
        assert_eq!(analysed.depth(&resource("db")).0, 3);
        // The masked node itself has no depth.
        let lib = analysed.ix(&component("lib"));
        assert_eq!(analysed.structure.depth(lib), None);
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Cycles and the cycle member label (the cycles; the label arrives later)
// ---------------------------------------------------------------------------------------

mod cycles {
    use super::*;

    #[test]
    fn three_node_cycle() {
        let analysed = Analysed::fixture("cycle");
        assert_eq!(analysed.cycles(), [components(&["x", "y", "z"])]);
        assert!(!analysed.structure.cycles()[0].through_multi_provider_api);
    }

    #[test]
    fn acyclic_shapes_report_no_cycle() {
        for fixture in ["linear-chain", "diamond", "multi-path", "star"] {
            let analysed = Analysed::fixture(fixture);
            assert!(analysed.cycles().is_empty(), "{fixture}");
            assert!(
                analysed.structure.self_consumptions().is_empty(),
                "{fixture}"
            );
        }
    }

    #[test]
    fn multi_provider_self_consumption_is_not_a_cycle() {
        let analysed = Analysed::fixture("self-consumption");
        let (pair_api, p1) = (api("pair-api"), component("p1"));
        for cycle in analysed.cycles() {
            assert!(!cycle.contains(&pair_api) && !cycle.contains(&p1));
        }
        // The two are mutually reachable, and listed apart (ADR 0014).
        let kept_out: Vec<Vec<String>> = analysed
            .structure
            .self_consumptions()
            .iter()
            .map(|members| analysed.ids(members))
            .collect();
        assert_eq!(kept_out, [vec![pair_api, p1]]);
    }

    #[test]
    fn sole_provider_self_consumption_is_not_a_cycle() {
        let analysed = Analysed::fixture("self-consumption");
        let (own_api, svc) = (api("own-api"), component("svc"));
        assert!(analysed.cycles().is_empty());
        for members in analysed.structure.self_consumptions() {
            let members = analysed.ids(members);
            assert!(!members.contains(&own_api) && !members.contains(&svc));
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Islands
// ---------------------------------------------------------------------------------------

mod islands {
    use super::*;

    #[test]
    fn disconnected() {
        let analysed = Analysed::fixture("disconnected");
        let islands = analysed.islands();
        let position = |members: Vec<String>| {
            islands
                .iter()
                .position(|island| *island == members)
                .unwrap_or_else(|| panic!("{members:?} is an island"))
        };
        let a = position(components(&["a1", "a2", "a3"]));
        let b = position(components(&["b1", "b2"]));
        let solo = position(components(&["solo"]));
        assert!(a < b && b < solo);

        let extra = position(vec![
            api("extra-api"),
            component("extra-p1"),
            component("extra-p2"),
        ]);
        assert!(
            extra < a,
            "same size, and its smallest member id sorts first"
        );
        let extra_svc = position(components(&["extra-svc"]));
        let extra_lib = position(components(&["extra-lib"]));
        assert_eq!(islands.len(), 6);
        // Among the islands of one node, the order is the one of the ids.
        assert!(extra_lib < extra_svc && extra_svc < solo);
        // The last named is an excluded type.
        let lib = analysed.ix(&component("extra-lib"));
        assert!(analysed.projection.is_masked(lib));
        assert_eq!(analysed.structure.island_of(lib), Some(extra_lib));
    }

    #[test]
    fn connected_shape_is_one_island() {
        let analysed = Analysed::fixture("bridge");
        let shape = components(&[
            "l1", "l2", "l3", "l4", "l5", "l6", "r1", "r2", "r3", "r4", "r5", "r6",
        ]);
        assert_eq!(shape.len(), 12);
        assert_eq!(analysed.islands()[0], shape);
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Articulation points and bridges
// ---------------------------------------------------------------------------------------

mod articulation_points_and_bridges {
    use super::*;

    fn cut(names: &[&str], pieces: &[usize], separated: usize) -> Cut {
        (components(names), pieces.to_vec(), separated)
    }

    #[test]
    fn linear_chain() {
        let analysed = Analysed::fixture("linear-chain");
        assert_eq!(
            analysed.shape_points(),
            [cut(&["b"], &[1, 2], 1), cut(&["c"], &[1, 2], 1)]
        );
        assert_eq!(
            analysed.shape_bridges(),
            [
                cut(&["a", "b"], &[1, 3], 1),
                cut(&["b", "c"], &[2, 2], 2),
                cut(&["c", "d"], &[1, 3], 1),
            ]
        );
    }

    #[test]
    fn star() {
        let analysed = Analysed::fixture("star");
        let hub = resource("h");
        assert_eq!(
            analysed.shape_points(),
            [(vec![hub.clone()], vec![1; 5], 4)]
        );
        let spokes: Vec<Cut> = ["s1", "s2", "s3", "s4", "s5"]
            .into_iter()
            .map(|spoke| (vec![component(spoke), hub.clone()], vec![1, 5], 1))
            .collect();
        assert_eq!(analysed.shape_bridges(), spokes);
    }

    #[test]
    fn diamond_and_multi_path_have_none() {
        for fixture in ["diamond", "multi-path"] {
            let analysed = Analysed::fixture(fixture);
            assert!(analysed.shape_points().is_empty(), "{fixture}");
            assert!(analysed.shape_bridges().is_empty(), "{fixture}");
        }
    }

    #[test]
    fn bridge_between_two_clusters() {
        let analysed = Analysed::fixture("bridge");
        assert_eq!(
            analysed.shape_points(),
            [cut(&["l1"], &[5, 6], 5), cut(&["r1"], &[5, 6], 5)]
        );
        assert_eq!(analysed.shape_bridges(), [cut(&["l1", "r1"], &[6, 6], 6)]);
        let bridge = analysed
            .structure
            .bridges()
            .iter()
            .find(|bridge| bridge.separated == 6)
            .expect("the bridge of the shape");
        assert_eq!(
            analysed.projection.link_edge_ids(bridge.link),
            [edge_id(&component("l1"), "technical", &component("r1"))]
        );
    }

    #[test]
    fn another_island_does_not_count() {
        let analysed = Analysed::fixture("disconnected");
        assert!(analysed.shape_points().contains(&cut(&["a2"], &[1, 1], 1)));
    }
}
