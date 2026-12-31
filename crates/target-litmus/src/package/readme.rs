//! The README of a package, for the person who runs it
//! (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).
//!
//! A text of the proposal is untrusted: it is written as a code span, by [`code`], and as
//! nothing else, so it is no link, no HTML and no line of its own. The commands hold three texts
//! of the proposal. The name of the engine and the namespace are DNS labels: the id follows from
//! the origin, and [`Exportable`] refuses another namespace. The selector is one `key=value` of
//! label characters: [`Exportable`] refuses any other.

use std::fmt::Write as _;

use target_proposal::FaultScope;

use super::{ENGINE, EXPERIMENT};
use crate::LITMUS_VERSION;
use crate::engine::RenderError;
use crate::exportable::Exportable;

/// The images of a run: the operator and the runner as the installation file of Litmus names
/// them, and the fault as its fault file does. A test holds the three to the vendored files.
const IMAGES: [&str; 3] = [
    "litmuschaos.docker.scarf.sh/litmuschaos/chaos-operator:3.33.0",
    "litmuschaos.docker.scarf.sh/litmuschaos/chaos-runner:3.33.0",
    "litmuschaos.docker.scarf.sh/litmuschaos/go-runner:3.33.0",
];

/// What Litmus documents for the account of a pod deletion: API group, resources, verbs. A test
/// holds the list to the vendored fault file.
const PERMISSIONS: [(&str, &str, &str); 11] = [
    (
        "core",
        "pods",
        "create, delete, get, list, patch, update, deletecollection",
    ),
    ("core", "events", "create, get, list, patch, update"),
    ("core", "configmaps", "get, list"),
    ("core", "pods/log", "get, list, watch"),
    ("core", "pods/exec", "get, list, create"),
    (
        "apps",
        "deployments, statefulsets, replicasets, daemonsets",
        "list, get",
    ),
    ("apps.openshift.io", "deploymentconfigs", "list, get"),
    ("core", "replicationcontrollers", "get, list"),
    ("argoproj.io", "rollouts", "list, get"),
    (
        "batch",
        "jobs",
        "create, list, get, delete, deletecollection",
    ),
    (
        "litmuschaos.io",
        "chaosengines, chaosexperiments, chaosresults",
        "create, list, get, patch, update, delete",
    ),
];

impl Exportable {
    pub(super) fn readme(&self) -> Result<String, RenderError> {
        let complete = self.proposal();
        let proposal = complete.proposal();
        let workload = complete.workload();
        let digest = proposal.digest()?;
        let engine = self.engine_name()?;
        let id = &proposal.id;
        let namespace = &workload.namespace;
        let environment = code(&workload.environment);
        let title = code(&proposal.title);
        let target = code(&proposal.origin.target_ref);
        let selector = code(&workload.selector);
        let label = &workload.selector;
        let account = code(&workload.service_account);
        let declared = if proposal.safety.approval_required {
            " The proposal declares that an approval is required."
        } else {
            ""
        };
        let fault = &proposal.fault;
        let (duration, interval) = (fault.duration_seconds, fault.interval_seconds);
        let rounds = match duration.div_ceil(interval) {
            1 => "1 round".to_owned(),
            rounds => format!("{rounds} rounds"),
        };
        let deleted = match fault.scope {
            FaultScope::OnePod {} => "one pod".to_owned(),
            FaultScope::Percent { percent } => format!(
                "{percent} percent of the pods it can pick, rounded down to whole pods and one \
                 pod at least,"
            ),
        };
        let probes = complete
            .probes()
            .fold(String::new(), |mut lines, (probe, url)| {
                let _ = writeln!(
                    lines,
                    "- {}: `GET` {}, expected status {}",
                    code(&probe.name),
                    code(url),
                    probe.expected_status
                );
                lines
            });
        let images = IMAGES.map(|image| format!("`{image}`")).join(", ");
        let permissions =
            PERMISSIONS
                .iter()
                .fold(String::new(), |mut rows, (group, resources, verbs)| {
                    let _ = writeln!(rows, "| {group} | {resources} | {verbs} |");
                    rows
                });

        Ok(format!(
            r#"# Litmus package `{id}`

Exported for the environment {environment}. TARGET cannot tell which cluster this is applied to.

Before any command below, read which cluster `kubectl` talks to:

```sh
kubectl config current-context
```

- Proposal: {title}
- Target: {target}
- Digest of the proposal: `{digest}`
- For Litmus {LITMUS_VERSION}, in operator mode

TARGET records no approval.{declared} Whether this experiment may run is for you to settle, before you start it, with whoever owns the workload and the namespace.

## What a run deletes

Nothing until you start it. Then the fault deletes {deleted} in each round, for {duration} s with {interval} s between two rounds: at most {rounds}.

- Every pod of kind `deployment` carrying {selector} in `{namespace}` can be picked. This can be the pods of more than one workload: Litmus picks among all of them.
- Litmus {LITMUS_VERSION} has no opt-in of the workload: any pod the selector matches, in a namespace where the service account may delete pods, can be deleted.
- The number of replicas is not known to TARGET. With one replica, "one pod" is every pod.
- A PodDisruptionBudget on the workload does not hold back a deletion by the fault: Litmus deletes through the pod API, which does not consult a budget.

The run observes, from a pod of `{namespace}`:

{probes}
Each is checked once before the fault: when it fails there, nothing is deleted. It is then checked until the deleted pods are running again, and a failure stops the experiment. That stop is not immediate: a pod can still be deleted after the failure.

The reading of a result assumes the deleted pod serves the probe URL. When the selector spans several workloads, a run can delete a pod that does not serve it.

## What the cluster must already have

This package holds none of these:

- the CRDs of Litmus {LITMUS_VERSION}, and its operator {LITMUS_VERSION} watching the namespace `{namespace}`;
- the service account {account} in `{namespace}`, with the permissions below;
- a registry its nodes can pull these images from, the last one at every run: {images};
- a network path from the pods of `{namespace}` to each probe URL above.

What Litmus documents for pod deletion, all of it in the namespace `{namespace}`. TARGET creates none of these permissions:

| API group | Resources | Verbs |
|---|---|---|
{permissions}
## Apply

Applying does not start this experiment: its engine is written with `engineState: stop`. It does change the namespace. See first what is there:

```sh
kubectl get chaosexperiments,chaosengines -n {namespace}
```

- Applying the first file replaces a `pod-delete` ChaosExperiment already in that namespace.
- Applying it while another engine set to `active` waits for a `pod-delete` ChaosExperiment in that namespace starts that engine.

One command for each file, in this order, from the directory of this README:

```sh
kubectl apply -n {namespace} -f {EXPERIMENT}
kubectl apply -n {namespace} -f {ENGINE}
```

- The fault file, `{EXPERIMENT}`, names no namespace. Applied without `-n`, it goes to the namespace of the current context and replaces a `pod-delete` ChaosExperiment there.
- The root of this package is not a GitOps source, nor a directory to apply: `package.json` is no Kubernetes resource.

## Count the pods first

TARGET did not count them. Right before you start, list the pods the selector matches:

```sh
kubectl get pods -n {namespace} -l {label}
```

- A pod is ready when `STATUS` is `Running` and `READY` shows the same number on both sides, as in `1/1`. When the list holds the pods of more than one workload, count those that serve the probe URL.
- With fewer than two ready, do not start: the run would test the restart of one pod. Its result can read `supports` all the same, and nothing in it shows the difference.

## Start

This deletes pods:

```sh
kubectl patch chaosengine {engine} -n {namespace} --type merge -p '{{"spec":{{"engineState":"active"}}}}'
```

Not verified: a GitOps controller that reverts drift would turn `active` back to `stop`, and that aborts the run. Under GitOps, the start is a commit.

## Stop

```sh
kubectl patch chaosengine {engine} -n {namespace} --type merge -p '{{"spec":{{"engineState":"stop"}}}}'
```

The stop is not immediate either: a pod can still be deleted after it.

## Export the result

When the run has ended, and before another run of this engine, which rewrites its ChaosResult:

```sh
kubectl get chaosresult {engine}-pod-delete -n {namespace} -o yaml > chaosresult.yaml
kubectl get chaosengine {engine} -n {namespace} -o yaml > chaosengine-after.yaml
```
"#
        ))
    }
}

/// A text as a Markdown code span on one line: what does not print is escaped, and the
/// delimiter is longer than any run of backticks inside.
fn code(text: &str) -> String {
    let mut line = String::new();
    for character in text.chars() {
        match character {
            '\'' | '"' | '\\' => line.push(character),
            _ => line.extend(character.escape_debug()),
        }
    }
    let longest = line
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let delimiter = "`".repeat(longest + 1);
    // A reader of Markdown takes one space off each side.
    let pad = if line.is_empty() || line.starts_with(['`', ' ']) || line.ends_with(['`', ' ']) {
        " "
    } else {
        ""
    };
    format!("{delimiter}{pad}{line}{pad}{delimiter}")
}

#[cfg(test)]
mod tests {
    use super::code;

    #[test]
    fn a_code_span_holds_any_text() {
        for (text, span) in [
            ("app=hub", "`app=hub`"),
            ("", "`  `"),
            (" a", "`  a `"),
            ("a`b", "``a`b``"),
            ("```", "```` ``` ````"),
            ("`a``", "``` `a`` ```"),
            ("a\n\n# b\r", "`a\\n\\n# b\\r`"),
            ("\u{1b}[2J\u{202e}", "`\\u{1b}[2J\\u{202e}`"),
            ("it's \"é\" \\", "`it's \"é\" \\`"),
            ("<b>[a](javascript:b)", "`<b>[a](javascript:b)`"),
        ] {
            assert_eq!(code(text), span, "{text:?}");
        }
    }
}
