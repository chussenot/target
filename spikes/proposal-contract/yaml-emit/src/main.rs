//! Question 10: can serde-saphyr =3.2.0 emit a Litmus-shaped manifest deterministically, with
//! no anchor, no folded line, and with every string a CRD types as string still a string for
//! a YAML 1.1 reader (Go's, which kubectl uses) and for a YAML 1.2 one?
//!
//! Writes into the directory given as the first argument:
//!   engine.<variant>.yaml   the same ChaosEngine-shaped value under each option set
//!   cases.json              the hostile strings, in order
//!   cases.<variant>.yaml    a ConfigMap whose `data` holds them: `data` is map[string]string,
//!                           so a strict Go decoder refuses any value that is not a string
//! and prints one line per check.

use std::collections::BTreeMap;
use std::path::PathBuf;

use canonical_extract::{canonical_json::to_canonical_json, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_saphyr::{DoubleQuoted, SerializerOptions, ser_options};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Engine {
    api_version: String,
    kind: String,
    metadata: Metadata,
    spec: Spec,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Metadata {
    name: String,
    namespace: String,
    labels: BTreeMap<String, String>,
    annotations: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Spec {
    engine_state: String,
    annotation_check: String,
    appinfo: AppInfo,
    chaos_service_account: String,
    experiments: Vec<Experiment>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AppInfo {
    appns: String,
    applabel: String,
    appkind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Experiment {
    name: String,
    env: Vec<Env>,
    /// An integer in the CRD: must stay an integer.
    retries: u32,
    /// A boolean in the CRD: must stay a boolean.
    #[serde(rename = "stopOnFailure")]
    stop_on_failure: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Env {
    name: String,
    value: String,
}

fn env(name: &str, value: &str) -> Env {
    Env { name: name.to_owned(), value: value.to_owned() }
}

fn engine() -> Engine {
    let digest = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    Engine {
        api_version: "litmuschaos.io/v1alpha1".to_owned(),
        kind: "ChaosEngine".to_owned(),
        metadata: Metadata {
            name: "target-checkout-7c2a-9f86d081".to_owned(),
            namespace: "shop".to_owned(),
            labels: [
                ("target.example/proposal-id", "checkout-7c2a"),
                ("target.example/digest", &digest[..16]),
                ("target.example/tool-version", "0.3.0"),
                // A version that reads as a float.
                ("target.example/litmus-version", "3.30"),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into(),
            annotations: [
                ("target.example/target-ref", "component:default/checkout".to_owned()),
                ("target.example/snapshot-id", digest.to_owned()),
                // Longer than 80 characters, with spaces: what a folding emitter wraps.
                (
                    "target.example/hypothesis",
                    "The target keeps answering while one of its pods is deleted: every probe \
                     answers 200 during the fault and after it, and no dependent is observed."
                        .to_owned(),
                ),
                // Longer than 80 characters, without a space.
                ("target.example/dependents", "component:default/a,".repeat(8)),
                ("target.example/notes", "first line\nsecond line: with a colon\n".to_owned()),
            ]
            .map(|(k, v)| (k.to_owned(), v))
            .into(),
        },
        spec: Spec {
            engine_state: "stop".to_owned(),
            annotation_check: "true".to_owned(),
            appinfo: AppInfo {
                appns: "shop".to_owned(),
                applabel: "app.kubernetes.io/name=checkout".to_owned(),
                appkind: "deployment".to_owned(),
            },
            chaos_service_account: "pod-delete-sa".to_owned(),
            experiments: vec![Experiment {
                name: "pod-delete".to_owned(),
                env: vec![
                    env("TOTAL_CHAOS_DURATION", "30"),
                    env("CHAOS_INTERVAL", "10"),
                    env("FORCE", "false"),
                    env("PODS_AFFECTED_PERC", "0"),
                    env("TARGET_PODS", ""),
                    env("SEQUENCE", "parallel"),
                ],
                retries: 1,
                stop_on_failure: true,
            }],
        },
    }
}

/// Strings that a YAML reader of some version resolves to something that is not a string
/// when they are written plain, or that break the syntax.
const HOSTILE: &[&str] = &[
    "true", "false", "True", "TRUE", "30", "0", "-0", "+1", "012", "0o17", "0x1F", "0b11",
    "1_000", "1e3", "1.5", ".5", "1.", "0.0", ".inf", "-.INF", ".nan", "", " ", "null", "Null",
    "NULL", "~", "yes", "no", "Yes", "NO", "on", "off", "On", "OFF", "y", "n", "Y", "N",
    "2026-12-30", "2026-12-30T10:00:00Z", "12:30:45", "1:2", "190:20:30.15", "<<", "=", "-",
    "---", "...", "- a", "a: b", "a:", ":a", "# c", "a #c", "a#c", " lead", "trail ", "\ttab",
    "@at", "`tick", "%pct", "!tag", "&anchor", "*alias", "{a}", "[a]", "a,b", "|", ">", "?",
    "? a", "'", "\"", "it's", "say \"hi\"", "back\\slash", "caf\u{e9}", "\u{1f600}",
    "two\nlines", "ends\n", "\u{0}nul", "\u{85}nel", "\u{2028}ls", "\u{feff}bom", "\r",
];

fn variants() -> Vec<(&'static str, SerializerOptions)> {
    vec![
        ("default", ser_options! {}),
        ("noblock", ser_options! { prefer_block_scalars: false }),
        // Literal blocks for text with line breaks, and never a folded line.
        ("nofold", ser_options! { folded_wrap_chars: usize::MAX }),
        ("quoteall", ser_options! { quote_all: true }),
        ("yaml12", ser_options! { yaml_12: true, no_lang_directive: true, prefer_block_scalars: false }),
    ]
}

#[derive(Serialize)]
struct ConfigMap<'a> {
    #[serde(rename = "apiVersion")]
    api_version: &'a str,
    kind: &'a str,
    metadata: BTreeMap<&'a str, &'a str>,
    data: BTreeMap<String, &'a str>,
}

/// One field forced to double quotes whatever it holds.
#[derive(Serialize)]
struct Forced {
    plain: String,
    forced: DoubleQuoted<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("usage: yaml-emit <out-dir>")?);
    std::fs::create_dir_all(&out)?;
    let engine = engine();

    std::fs::write(out.join("cases.json"), serde_json::to_string_pretty(HOSTILE)?)?;
    let data: BTreeMap<String, &str> =
        HOSTILE.iter().enumerate().map(|(i, s)| (format!("k{i:03}"), *s)).collect();
    let config_map = ConfigMap {
        api_version: "v1",
        kind: "ConfigMap",
        metadata: [("name", "cases")].into(),
        data,
    };

    for (name, options) in variants() {
        // 1. Deterministic in process: the same value twice, the same bytes.
        let once = serde_saphyr::to_string_with_options(&engine, options.clone())?;
        let twice = serde_saphyr::to_string_with_options(&engine.clone(), options.clone())?;
        std::fs::write(out.join(format!("engine.{name}.yaml")), &once)?;
        println!("{name}: same bytes twice in process: {}", once == twice);

        // 2. Key order: struct fields as declared, map keys as the BTreeMap gives them.
        let api = once.find("apiVersion:").unwrap_or(usize::MAX);
        let kind = once.find("\nkind:").unwrap_or(0);
        let spec = once.find("\nspec:").unwrap_or(0);
        println!("{name}: struct fields in declaration order: {}", api < kind && kind < spec);

        // 3. No anchor, no alias, no tag, no document marker, no folded or literal block.
        let structural = |needle: &str| {
            once.lines().any(|line| {
                let value = line.split_once(": ").map_or("", |(_, v)| v);
                value.starts_with(needle)
            })
        };
        println!(
            "{name}: anchors {} aliases {} tags {} folded {} literal {} doc-marker {} longest-line {}",
            structural("&"),
            structural("*"),
            structural("!"),
            structural(">"),
            structural("|"),
            once.starts_with("---") || once.starts_with('%'),
            once.lines().map(|l| l.chars().count()).max().unwrap_or(0),
        );

        // 4. Round trip through serde-saphyr's own reader, into the typed value.
        let back: Result<Engine, _> = serde_saphyr::from_str(&once);
        println!("{name}: round trip equal: {}", back.as_ref().is_ok_and(|b| *b == engine));

        // 5. The hostile strings, as a ConfigMap for the Go and Python readers, and through
        //    serde-saphyr's reader into Vec<String>.
        match serde_saphyr::to_string_with_options(&config_map, options.clone()) {
            Ok(text) => {
                std::fs::write(out.join(format!("cases.{name}.yaml")), &text)?;
                #[derive(Deserialize)]
                struct Back {
                    data: BTreeMap<String, String>,
                }
                let back: Result<Back, _> = serde_saphyr::from_str(&text);
                let same = back.as_ref().is_ok_and(|b| {
                    b.data.values().map(String::as_str).eq(HOSTILE.iter().copied())
                });
                println!("{name}: {} hostile strings round trip as strings: {same}", HOSTILE.len());
                if let Err(error) = back {
                    println!("{name}: reader error: {error}");
                }
            }
            Err(error) => println!("{name}: hostile strings NOT written: {error}"),
        }
    }

    // 5b. Every value forced to double quotes by its type, whatever the options say.
    let forced: BTreeMap<String, DoubleQuoted<String>> = HOSTILE
        .iter()
        .enumerate()
        .map(|(i, s)| (format!("k{i:03}"), DoubleQuoted((*s).to_owned())))
        .collect();
    #[derive(Serialize)]
    struct ForcedMap<'a> {
        #[serde(rename = "apiVersion")]
        api_version: &'a str,
        kind: &'a str,
        metadata: BTreeMap<&'a str, &'a str>,
        data: BTreeMap<String, DoubleQuoted<String>>,
    }
    let text = serde_saphyr::to_string(&ForcedMap {
        api_version: "v1",
        kind: "ConfigMap",
        metadata: [("name", "cases")].into(),
        data: forced,
    })?;
    let data_lines: Vec<&str> = text.lines().filter(|line| line.starts_with("  k")).collect();
    println!(
        "forced: {} of {} values are written between double quotes",
        data_lines.iter().filter(|line| line.split_once(": ").is_some_and(|(_, v)| v.starts_with('"') && v.ends_with('"'))).count(),
        data_lines.len()
    );
    std::fs::write(out.join("cases.forced.yaml"), &text)?;

    // 6. A field forced to double quotes, beside the same value left to the emitter.
    let forced = Forced { plain: "parallel".to_owned(), forced: DoubleQuoted("parallel".to_owned()) };
    print!("wrapper:\n{}", serde_saphyr::to_string(&forced)?);

    // 7. Unknown fields and duplicate keys are refused on reading.
    let yaml = serde_saphyr::to_string_with_options(&engine, ser_options! { prefer_block_scalars: false })?;
    let unknown = yaml.replacen("kind: ChaosEngine", "kind: ChaosEngine\nstatus: running", 1);
    println!("unknown field refused: {}", serde_saphyr::from_str::<Engine>(&unknown).is_err());
    let duplicate = yaml.replacen("kind: ChaosEngine", "kind: ChaosEngine\nkind: Other", 1);
    println!("duplicate key refused: {}", serde_saphyr::from_str::<Engine>(&duplicate).is_err());
    // A number where the type says string: what does the reader do with `value: 30`?
    let unquoted = yaml.replacen("value: '30'", "value: 30", 1).replacen("value: \"30\"", "value: 30", 1);
    println!(
        "unquoted 30 read into a String field: {:?}",
        serde_saphyr::from_str::<Engine>(&unquoted).map(|e| e.spec.experiments[0].env[0].value.clone()).map_err(|e| e.to_string().lines().next().unwrap_or("").to_owned())
    );

    // 8. YAML and JSON are two serializations of one document: one digest.
    let from_yaml: Engine = serde_saphyr::from_str(&yaml)?;
    let from_json: Engine = serde_json::from_str(&serde_json::to_string_pretty(&engine)?)?;
    let a = sha256_hex(&to_canonical_json(&from_yaml)?);
    let b = sha256_hex(&to_canonical_json(&from_json)?);
    println!("digest from YAML {a}\ndigest from JSON {b}\nsame: {}", a == b);
    Ok(())
}
