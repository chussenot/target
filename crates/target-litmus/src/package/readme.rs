//! The README of a package, for the person who runs it
//! (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).
//!
//! A text of the proposal is untrusted: it is written as a code span, by [`code`], and as
//! nothing else, so it is no link, no HTML and no line of its own. The commands hold four texts
//! of the proposal. The name of the engine and the namespace are DNS labels: the id follows from
//! the origin, and [`Exportable`] refuses another namespace. The start of the digest is
//! hexadecimal. The selector is one `key=value` of
//! label characters: [`Exportable`] refuses any other.

use std::fmt::Write as _;

use target_proposal::FaultScope;

use super::{ENGINE, EXPERIMENT};
use crate::LITMUS_VERSION;
use crate::engine::RenderError;
use crate::engine::digest_prefix;
use crate::exportable::Exportable;

/// The images of a run: the operator and the runner as the installation file of Litmus names
/// them, and the fault as its fault file does. A test holds the three to the vendored files.
const IMAGES: [&str; 3] = [
    "litmuschaos.docker.scarf.sh/litmuschaos/chaos-operator:3.33.0",
    "litmuschaos.docker.scarf.sh/litmuschaos/chaos-runner:3.33.0",
    "litmuschaos.docker.scarf.sh/litmuschaos/go-runner:3.33.0",
];

/// The guide for whoever owns the namespace. A test holds it to a page of the site.
const PREPARATION: &str =
    "https://chussenot.github.io/target/how-to/prepare-a-namespace-for-an-experiment/";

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
        let short_digest = digest_prefix(&digest);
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

How to prepare and check each of them, for whoever owns the namespace: <{PREPARATION}>.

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

This deletes pods. Have the two commands of the next section ready: they are run during the run.

```sh
kubectl patch chaosengine {engine} -n {namespace} --type merge -p '{{"spec":{{"engineState":"active"}}}}'
```

Not verified: a GitOps controller that reverts drift would turn `active` back to `stop`, and that aborts the run. Under GitOps, the start is a commit.

## Follow the run

When a probe that watches the hypothesis fails, or somebody stops the run, it is aborted: the pod of the experiment is deleted, and its log with it. That log alone shows whether the failure came before or after the first deletion. Write it to a file while the run goes on.

Right after the start, list the pod of the experiment. Repeat until its `STATUS` is `Running`, some seconds, or longer while its image is pulled:

```sh
kubectl get pods -n {namespace} -l target.internal/proposal-id={id},target.internal/proposal-digest={short_digest}
```

Then at once, and leave it until it ends by itself, with the experiment. Started late, it still writes the log from its first line, as long as the pod is there:

```sh
kubectl logs -n {namespace} -l target.internal/proposal-id={id},target.internal/proposal-digest={short_digest} --tail=-1 --timestamps -f > experiment.log
```

Then read the status of the engine and the verdict, and repeat until the run has ended:

```sh
kubectl get chaosengine {engine} -n {namespace} -o jsonpath='{{.status.engineStatus}} {{.status.experiments[0].verdict}}{{"\n"}}'
```

The run has ended when it prints `completed` or `stopped` followed by a verdict other than `Awaited`.

When nothing starts:

- Still an empty line a minute after the start: no operator of Litmus acts on `{namespace}`. It does not run, or it watches another namespace.
- `initialized` and no pod of the experiment: the service account is missing or lacks a permission above, or an image cannot be pulled.
- An apply command refused with `no matches for kind`: the CRDs of Litmus are missing.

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

## Send it back

Give `chaosresult.yaml`, `chaosengine-after.yaml` and `experiment.log` to whoever handed you this package, with the number of ready pods you counted. They hold names and addresses of the cluster. The first two are attached to the proposal this package was made from, `{id}`, with `target result attach <proposal-file> --from chaosresult.yaml --engine chaosengine-after.yaml`. The log is attached to nothing: keep it with them, to read a failed probe.

## Clean up

Delete nothing before the export: the ChaosResult goes with the clean-up. A run leaves in `{namespace}` the engine, the pod of its runner, the job and the pod of the experiment unless the run was aborted, the ChaosResult and the ChaosExperiment. The operator removes the runner, the job and the pod when the engine is deleted:

```sh
kubectl delete chaosengine {engine} -n {namespace}
kubectl delete chaosresult {engine}-pod-delete -n {namespace}
```

This then lists nothing:

```sh
kubectl get jobs,pods -n {namespace} -l target.internal/proposal-id={id},target.internal/proposal-digest={short_digest}
```

The ChaosExperiment `pod-delete` is not of this package alone: it may serve other engines of `{namespace}`. See which are left:

```sh
kubectl get chaosengines -n {namespace}
```

Only when there is none, and nobody else uses it:

```sh
kubectl delete chaosexperiment pod-delete -n {namespace}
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
