//! The YAML writer (ADR 0019): the same bytes for the same proposal, and text that stays text
//! for a reader of YAML 1.1. Quotes are asserted on the bytes written, since the crate's own
//! reader proves nothing about them.

use target_proposal::Proposal;

const COMPLETE: &str = include_str!("documents/complete.yaml");

/// Texts a YAML reader of some version takes for something else than text when they are
/// written without quotes.
const NOT_PLAIN: [&str; 37] = [
    "true",
    "False",
    "yes",
    "NO",
    "on",
    "Off",
    "y",
    "N",
    "null",
    "~",
    "",
    " ",
    "30",
    "-0",
    "012",
    "0x1F",
    "1_000",
    "1e3",
    "1.5",
    ".inf",
    ".nan",
    "2026-12-30",
    "12:30:45",
    "<<",
    "=",
    "- a",
    "a: b",
    "# c",
    "a #c",
    " lead",
    "trail ",
    "@at",
    "!tag",
    "&anchor",
    "*alias",
    "{a}",
    "[a]",
];

fn complete() -> Proposal {
    Proposal::from_yaml(COMPLETE).expect("the document is a proposal")
}

fn written(title: &str) -> String {
    let mut proposal = complete();
    proposal.title = title.to_owned();
    let yaml = proposal.to_yaml().expect("YAML");
    let back = Proposal::from_yaml(&yaml).expect("a proposal");
    assert_eq!(back, proposal, "{title:?}");
    yaml
}

/// The text after `title: ` on its line.
fn title_line(yaml: &str) -> &str {
    yaml.lines()
        .find_map(|line| line.strip_prefix("title: "))
        .expect("a title on its line")
}

#[test]
fn the_same_proposal_gives_the_same_bytes() {
    let yaml = complete().to_yaml().expect("YAML");
    assert_eq!(yaml, COMPLETE);
    assert_eq!(complete().to_yaml().expect("YAML"), yaml);
}

#[test]
fn text_that_reads_as_something_else_is_quoted() {
    for text in NOT_PLAIN {
        let yaml = written(text);
        let title = title_line(&yaml);
        assert!(
            title == format!("\"{text}\"") || title == format!("'{text}'"),
            "{text:?} is written {title}"
        );
    }
}

#[test]
fn control_characters_and_line_breaks_read_back() {
    for text in [
        "two\nlines",
        "ends\n",
        "\n",
        "\ttab",
        "\r",
        "\u{0}nul",
        "\u{85}nel",
        "\u{2028}ls",
        "\u{feff}bom",
        "caf\u{e9} \u{1f600}",
        "it's \"quoted\" \\ here",
        "---",
        "...",
        "- ",
        "? a",
    ] {
        written(text);
    }
}

#[test]
fn a_long_text_stays_on_one_line() {
    let text = "a long sentence of a hypothesis ".repeat(20) + "ends";
    assert_eq!(title_line(&written(&text)), text);
}

#[test]
fn an_absent_field_is_not_written() {
    let mut proposal = complete();
    proposal.owner = None;
    proposal.workload.selector = None;
    let yaml = proposal.to_yaml().expect("YAML");
    assert!(!yaml.contains("null") && !yaml.contains("\nowner:") && !yaml.contains("  selector:"));
    assert_eq!(Proposal::from_yaml(&yaml), Ok(proposal));
}
