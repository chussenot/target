//! Disposable: how far each label is from the threshold that gave it, and what moves it.
//! `stability DATA SEEDS`, for docs/explanation/studies/label-stability.md.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rayon::prelude::*;
use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::dto::targets::LabelId;
use target_core::projection::{EdgeIx, NodeIx, Projection};

const LABELS: [LabelId; 8] = LabelId::ALL;
type Held = BTreeMap<&'static str, BTreeSet<String>>;

fn held(a: &Analysis) -> Held {
    let mut out: Held = LABELS.iter().map(|l| (l.id(), BTreeSet::new())).collect();
    for (ix, node) in a.targets() {
        for label in &node.labels {
            out.get_mut(label.id.id()).unwrap().insert(a.projection().node(ix).id.clone());
        }
    }
    out
}

/// SplitMix64: the seed is printed, the sequence is the same everywhere.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn histogram(name: &str, values: &[usize]) {
    let cut = |from: usize, to: usize| values.iter().filter(|&&v| v >= from && v < to).count();
    println!("{name} labelled={} at_floor={} one_above={} two_to_four_above={} five_or_more_above={}",
        values.len(), cut(0, 1), cut(1, 2), cut(2, 5), cut(5, usize::MAX));
}

/// The nodes that reach `to` (itself left out) when the pair `cut` is not followed.
fn dependents(p: &Projection, to: NodeIx, cut: Option<(NodeIx, NodeIx)>, seen: &mut [u32], mark: u32) -> Vec<NodeIx> {
    let mut queue = vec![to];
    seen[to.0] = mark;
    let mut head = 0;
    while head < queue.len() {
        let v = queue[head];
        head += 1;
        for w in p.dependents(v) {
            if seen[w.0] != mark && cut != Some((w, v)) {
                seen[w.0] = mark;
                queue.push(w);
            }
        }
    }
    queue.remove(0);
    queue
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args[2].parse().unwrap();
    let selected = SnapshotStore::open(Path::new(&args[1])).select(&Selector::parse("latest")).unwrap();
    let content = &selected.snapshot.content;
    let config = AnalysisConfig::default();
    let a = Analysis::compute(content, &config).unwrap();
    let p = a.projection();
    let base = held(&a);
    let n = a.targets().count();
    let top = config.thresholds.top_rank(n);
    println!("# {} targets, top 5 percent ends at rank {top}", n);

    println!("# 1. rank and floor: what a label with both conditions is decided by");
    let decide = |name: &str, rows: Vec<(f64, usize)>| {
        let (mut both, mut floor_only, mut rank_only) = (0, 0, 0);
        for &(value, rank) in &rows {
            match (value >= 5.0, rank <= top) {
                (true, true) => both += 1,
                (true, false) => floor_only += 1,
                (false, true) => rank_only += 1,
                _ => {}
            }
        }
        println!("decide.{name} both={both} floor_met_but_rank_refuses={floor_only} rank_met_but_floor_refuses={rank_only}");
    };
    #[allow(clippy::cast_precision_loss)]
    {
        decide("fan-in-hub", a.targets().map(|(_, x)| (x.fan_in.direct.len() as f64, x.fan_in_rank)).collect());
        decide("fan-out-hub", a.targets().map(|(_, x)| (x.fan_out.direct.len() as f64, x.fan_out_rank)).collect());
    }
    decide("transit-point", a.targets().map(|(_, x)| (x.betweenness.before_normalization, x.betweenness.rank)).collect());

    println!("# 2. distance above the floor of 5");
    let with = |label: LabelId, f: &dyn Fn(NodeIx, &target_core::analysis::NodeAnalysis) -> usize| -> Vec<usize> {
        a.targets().filter(|(_, x)| x.labels.iter().any(|l| l.id == label)).map(|(ix, x)| f(ix, x)).collect()
    };
    histogram("margin.fan-in-hub", &with(LabelId::FanInHub, &|_, x| x.fan_in.direct.len() - 5));
    histogram("margin.fan-out-hub", &with(LabelId::FanOutHub, &|_, x| x.fan_out.direct.len() - 5));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    histogram("margin.transit-point", &with(LabelId::TransitPoint, &|_, x| x.betweenness.before_normalization as usize - 5));
    histogram("margin.potential-spof", &with(LabelId::PotentialSpof, &|_, x| x.blast_radius - 5));
    let span = |x: &target_core::analysis::NodeAnalysis| (x.transitive.systems, x.transitive.owners);
    let spof: Vec<_> = a.targets().filter(|(_, x)| x.labels.iter().any(|l| l.id == LabelId::PotentialSpof)).collect();
    println!("span.potential-spof neither_systems_nor_owners_above_2={} by_systems_only={} by_owners_only={}",
        spof.iter().filter(|(_, x)| span(x).0 <= 2 && span(x).1 <= 2).count(),
        spof.iter().filter(|(_, x)| span(x).0 >= 2 && span(x).1 < 2).count(),
        spof.iter().filter(|(_, x)| span(x).0 < 2 && span(x).1 >= 2).count());

    println!("# 3. potential-spof: the label when one declared pair is withdrawn, each pair in turn");
    println!("# count: fewer than 5 dependents left; span: fewer than 2 systems and fewer than 2 owners left");
    let declared: BTreeMap<&str, (Option<&str>, Option<&str>)> = content.nodes.iter()
        .map(|n| (n.id.as_str(), (n.system.as_deref(), n.owner.as_deref()))).collect();
    // The rule of the label: `(the count holds, the span holds)`.
    let rule = |dependents: &[NodeIx]| {
        let left: Vec<_> = dependents.iter().filter(|&&d| !p.is_masked(d)).map(|d| declared[p.node(*d).id.as_str()]).collect();
        let systems: BTreeSet<_> = left.iter().filter_map(|x| x.0).collect();
        let owners: BTreeSet<_> = left.iter().filter_map(|x| x.1).collect();
        (left.len() >= 5, systems.len() >= 2 || owners.len() >= 2)
    };
    let mut seen = vec![0u32; p.node_count()];
    let mut mark = 0;
    let mut single = BTreeMap::new();
    let (mut by_radius, mut cause, mut shown) = (BTreeMap::<&str, [usize; 3]>::new(), BTreeMap::<&str, usize>::new(), BTreeMap::<&str, usize>::new());
    for (ix, x) in &spof {
        mark += 1;
        let all = dependents(p, *ix, None, &mut seen, mark);
        assert_eq!(rule(&all), (true, true), "the rule of this program is the rule of the label");
        let inside: BTreeSet<NodeIx> = all.iter().copied().chain([*ix]).collect();
        let (mut count_falls, mut label_falls, mut ends) = (false, false, BTreeSet::new());
        for &v in &inside {
            for w in p.dependents(v).filter(|w| inside.contains(w)) {
                mark += 1;
                let (count, span) = rule(&dependents(p, *ix, Some((w, v)), &mut seen, mark));
                count_falls |= !count;
                label_falls |= !count || !span;
                if !count || !span { ends.insert((w, v)); }
            }
        }
        single.insert(p.node(*ix).id.clone(), label_falls);
        let bucket = match x.blast_radius { 5 | 6 => "05-06", 7..=19 => "07-19", _ => "20+" };
        let entry = by_radius.entry(bucket).or_default();
        entry[0] += 1;
        entry[1] += usize::from(count_falls);
        entry[2] += usize::from(label_falls);
        *cause.entry(match (count_falls, label_falls) { (true, _) => "count", (_, true) => "span_only", _ => "stays" }).or_default() += 1;
        if label_falls {
            // What a dossier lists first: the incoming pair of the greatest betweenness, then by edge ids.
            let mut listed: Vec<_> = p.incoming(*ix).iter().collect();
            listed.sort_by(|a_, b_| {
                let value = |q: &target_core::projection::PairIx| a.betweenness().pair(*q).map_or(0.0, |v| v.value);
                value(b_).total_cmp(&value(a_)).then_with(|| p.edge_ids(**a_).cmp(p.edge_ids(**b_)))
            });
            let first = p.pair(*listed[0]);
            let key = if !ends.contains(&(first.source, first.target)) { "first_listed_does_not" } else if listed.len() == 1 { "only_incoming_relation" } else { "first_listed_of_several" };
            *shown.entry(key).or_default() += 1;
        }
    }
    println!("single-pair.potential-spof {cause:?}");
    for (bucket, [all, count, label]) in by_radius {
        println!("single-pair.radius={bucket} labelled={all} count_falls={count} label_falls={label}");
    }
    println!("# where the dossier shows a pair that makes the label fall, among its incoming relations, the greatest betweenness first");
    println!("single-pair.shown {shown:?}");

    println!("# 4. one floor moved by one");
    let change = |name: &str, other: &Held| {
        for (label, before) in &base {
            let after = &other[label];
            let (lost, gained) = (before.difference(after).count(), after.difference(before).count());
            if lost + gained > 0 {
                println!("{name} label={label} before={} lost={lost} gained={gained}", before.len());
            }
        }
    };
    for floor in [4, 6, 10] {
        let t = Thresholds { fan_in_floor: floor, fan_out_floor: floor, transit_floor: floor, potential_spof_floor: floor, separated_floor: floor, ..Thresholds::default() };
        change(&format!("floors={floor}"), &held(&Analysis::compute(content, &config.clone().with_thresholds(t)).unwrap()));
    }
    for percent in [4, 6] {
        let t = Thresholds { top_percent: percent, ..Thresholds::default() };
        change(&format!("top-percent={percent}"), &held(&Analysis::compute(content, &config.clone().with_thresholds(t)).unwrap()));
    }

    println!("# 5. a share of the declared edges removed at random, {seeds} seeds: median and range over the seeds");
    for share in [1_usize, 5, 10] {
        let runs: Vec<(Held, usize)> = (0..seeds).into_par_iter().map(|seed| {
            let mut state = 20_270_101 + seed;
            let edges = p.edges().len();
            let wanted = (edges * share).div_ceil(100);
            let mut removed = BTreeSet::new();
            while removed.len() < wanted {
                removed.insert(EdgeIx((next(&mut state) % edges as u64) as usize));
            }
            (held(&a.without(content, &BTreeSet::new(), &removed, true, None)), wanted)
        }).collect();
        for (label, before) in &base {
            if before.is_empty() { continue; }
            let mid = |mut v: Vec<usize>| { v.sort_unstable(); format!("{}[{}..{}]", v[v.len() / 2], v[0], v[v.len() - 1]) };
            let lost = mid(runs.iter().map(|(h, _)| before.difference(&h[label]).count()).collect());
            let gained = mid(runs.iter().map(|(h, _)| h[label].difference(before).count()).collect());
            println!("removed={share}% edges={} label={label} before={} lost={lost} gained={gained}", runs[0].1, before.len());
        }
        // Does the margin of part 3 tell which ones go?
        for fragile in [true, false] {
            let group: Vec<&String> = single.iter().filter(|(_, f)| **f == fragile).map(|(id, _)| id).collect();
            let losses: usize = runs.iter().map(|(h, _)| group.iter().filter(|id| !h["potential-spof"].contains(**id)).count()).sum();
            println!("removed={share}% potential-spof single_pair_takes_label={fragile} labelled={} lost_share={:.3}", group.len(), losses as f64 / (group.len().max(1) * runs.len()) as f64);
        }
    }

    println!("# 5b. the same 5 percent, by the margin a dossier shows today");
    let runs: Vec<Held> = (0..seeds).into_par_iter().map(|seed| {
        let mut state = 20_270_101 + seed;
        let edges = p.edges().len();
        let mut removed = BTreeSet::new();
        while removed.len() < (edges * 5).div_ceil(100) { removed.insert(EdgeIx((next(&mut state) % edges as u64) as usize)); }
        held(&a.without(content, &BTreeSet::new(), &removed, false, None))
    }).collect();
    for (low, high) in [(5, 6), (7, 9), (10, 19), (20, usize::MAX)] {
        for fragile in [true, false] {
            let group: Vec<&String> = spof.iter().filter(|(ix, x)| x.blast_radius >= low && x.blast_radius <= high && single[&p.node(*ix).id] == fragile).map(|(ix, _)| &p.node(*ix).id).collect();
            if group.is_empty() { continue; }
            let losses: usize = runs.iter().map(|h| group.iter().filter(|id| !h["potential-spof"].contains(**id)).count()).sum();
            println!("removed=5% radius_from={low} single_pair_takes_label={fragile} labelled={} lost_share={:.3}", group.len(), losses as f64 / (group.len() * runs.len()) as f64);
        }
    }

    println!("# 6. concentration: the top 1 percent by direct dependents, and the labels they carry");
    let mut by_fan: Vec<_> = a.targets().collect();
    by_fan.sort_by_key(|(ix, x)| (usize::MAX - x.fan_in.direct.len(), ix.0));
    let first = n.div_ceil(100);
    let carries = |label: LabelId| by_fan[..first].iter().filter(|(_, x)| x.labels.iter().any(|l| l.id == label)).count();
    println!("concentration targets={first} smallest_fan_in={} fan-in-hub={} potential-spof={} shared-resource={}", by_fan[first - 1].1.fan_in.direct.len(), carries(LabelId::FanInHub), carries(LabelId::PotentialSpof), carries(LabelId::SharedResource));
    let total: usize = p.pairs().len();
    let mut sum = 0;
    for (i, (_, x)) in by_fan.iter().enumerate() {
        sum += x.fan_in.direct.len();
        if [1, 5, 10, 20, first, 2 * first].contains(&(i + 1)) {
            println!("concentration.top={} direct_dependents={sum} share_of_pairs_percent={:.1}", i + 1, 100.0 * sum as f64 / total as f64);
        }
    }
    println!("# 7. several at once: the union of the blast radii of the k largest against their sum");
    let mut by_radius: Vec<_> = a.targets().collect();
    by_radius.sort_by_key(|(ix, x)| (usize::MAX - x.blast_radius, ix.0));
    let mut union = BTreeSet::new();
    let mut sum = 0;
    for (i, (ix, x)) in by_radius.iter().enumerate().take(20) {
        mark += 1;
        union.extend(dependents(p, *ix, None, &mut seen, mark).into_iter().filter(|d| !p.is_masked(*d)));
        sum += x.blast_radius;
        if [1, 2, 5, 10, 20].contains(&(i + 1)) { println!("union.top={} union={} sum={sum}", i + 1, union.len()); }
    }
    println!("# 8. labels by target");
    let mut counts = BTreeMap::<usize, usize>::new();
    for (_, x) in a.targets() { *counts.entry(x.labels.len()).or_default() += 1; }
    println!("labels-per-target {counts:?}");
    for (label, set) in &base { println!("count label={label} targets={} percent={:.1}", set.len(), 100.0 * set.len() as f64 / n as f64); }
}
