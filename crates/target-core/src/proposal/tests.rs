//! The properties of a draft on generated catalogs. The scenarios of the spec run on the
//! fixtures, in `crates/target-core/tests/` and `crates/target-cli/tests/`.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use target_proposal::{Completeness, Proposal, Source};

use super::answer;
use crate::TOOL_VERSION;
use crate::analysis::Analysis;
use crate::config::{AnalysisConfig, Thresholds};
use crate::dto::proposal::DraftAnswer;
use crate::model::{CATALOG_URL_FILE, Content, Meta, Snapshot};
use crate::projection::tests::{Rng, SEEDS, generated};

/// Texts a catalog could hold, the ones a reader of YAML or a terminal could trip on included.
const TEXTS: [&str; 9] = [
    "",
    "shop",
    "app=shop",
    "app=shop,tier in (web, api)",
    "not a selector!",
    "on",
    "0x1f",
    "a: b # c",
    "line\nbreak\u{1b}[2J{{ x }}",
];

/// A generated catalog, and the raw entity of most of its nodes with some annotations.
fn generated_catalog(rng: &mut Rng) -> (Content, BTreeMap<String, Value>) {
    let mut content = generated(rng);
    for node in &mut content.nodes {
        node.system = Some(format!("system:default/s{}", rng.below(3)));
        node.owner = Some(format!("group:default/g{}", rng.below(3)));
    }
    let raw = content
        .nodes
        .iter()
        .filter_map(|node| {
            if !rng.chance(80) {
                return None;
            }
            let mut annotations = serde_json::Map::new();
            for key in ["label-selector", "id", "namespace", "cluster"] {
                if rng.chance(50) {
                    let text = *rng.pick(&TEXTS);
                    annotations.insert(format!("backstage.io/kubernetes-{key}"), json!(text));
                }
            }
            let entity = json!({"metadata": {"name": node.name, "annotations": annotations}});
            Some((node.id.clone(), entity))
        })
        .collect();
    (content, raw)
}

fn snapshot(content: Content, raw: BTreeMap<String, Value>) -> Snapshot {
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec!["component".to_owned()],
        drift: false,
    };
    Snapshot::new(content, raw, meta).expect("a valid content")
}

fn analyse(snapshot: &Snapshot) -> Analysis {
    let config = AnalysisConfig::default().with_thresholds(Thresholds {
        top_percent: 100,
        fan_in_floor: 1,
        fan_out_floor: 1,
        transit_floor: 1,
        potential_spof_floor: 1,
        separated_floor: 1,
    });
    Analysis::compute(&snapshot.content, &config).expect("a projection")
}

/// Two runs give the same bytes, in YAML and in JSON, and every draft is a valid proposal that
/// its own YAML gives back.
#[test]
fn two_runs_give_the_same_bytes_and_every_draft_is_valid() {
    let mut drafts = 0;
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let (content, raw) = generated_catalog(&mut rng);
        // The same content, given in another order.
        let mut shuffled = content.clone();
        rng.shuffle(&mut shuffled.nodes);
        rng.shuffle(&mut shuffled.edges);
        let first = snapshot(content, raw.clone());
        let second = snapshot(shuffled, raw);
        let (one, two) = (analyse(&first), analyse(&second));
        for (ix, _) in one.targets() {
            let id = &one.projection().node(ix).id;
            let given = answer(&first, &one, id, None)
                .unwrap_or_else(|error| panic!("seed {seed}, {id}: {error}"));
            let again = answer(&second, &two, id, None)
                .unwrap_or_else(|error| panic!("seed {seed}, {id}: {error}"));
            let json = |answer| serde_json::to_string(answer).expect("an answer serializes");
            assert_eq!(json(&given), json(&again), "seed {seed}, {id}");
            let (DraftAnswer::Draft(draft), DraftAnswer::Draft(again)) = (given, again) else {
                continue;
            };
            drafts += 1;
            let yaml = draft.proposal.to_yaml().expect("a draft is written");
            assert_eq!(yaml, again.proposal.to_yaml().expect("a draft is written"));
            let read = Proposal::from_yaml(&yaml)
                .unwrap_or_else(|error| panic!("seed {seed}, {id}: {error}\n{yaml}"));
            assert_eq!(read, draft.proposal, "seed {seed}, {id}");
            assert!(
                matches!(read.validate(), Ok(Completeness::Incomplete(_))),
                "seed {seed}, {id}: {:?}",
                read.validate()
            );
            for entry in &read.resolution {
                assert_ne!(entry.source, Source::Supplied, "seed {seed}, {id}");
            }
        }
    }
    assert!(drafts > 500, "{drafts} drafts");
}
