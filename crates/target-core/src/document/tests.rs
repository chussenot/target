use super::{Block, Document, catalog, text};

fn markdown(blocks: Vec<Block>) -> String {
    Document { blocks }.to_markdown()
}

#[test]
fn the_blocks_render_as_markdown() {
    let rendered = markdown(vec![
        Block::Heading {
            level: 1,
            line: vec![text("Title")],
        },
        Block::Paragraph(vec![
            text("A paragraph about "),
            catalog("component:default/a"),
        ]),
        Block::Facts(vec![("Snapshot".to_owned(), vec![catalog("abc")])]),
        Block::Table {
            headers: vec!["Kind".to_owned(), "Entities".to_owned()],
            numeric: vec![false, true],
            rows: vec![vec![vec![catalog("api")], vec![text("3")]]],
        },
        Block::List(vec![vec![catalog("x"), text(": one")]]),
    ]);
    assert_eq!(
        rendered,
        "# Title\n\n\
         A paragraph about `component:default/a`\n\n\
         - **Snapshot:** `abc`\n\n\
         | Kind | Entities |\n| --- | ---: |\n| `api` | 3 |\n\n\
         - `x`: one\n"
    );
}

#[test]
fn catalog_text_cannot_be_markup() {
    let hostile =
        "UI kit [docs](https://example.invalid/ui-kit) | v2 <script>alert(1)</script> *b*";
    let rendered = markdown(vec![Block::List(vec![vec![catalog(hostile)]])]);
    // In a code span, as it was written: Markdown reads nothing inside it.
    assert_eq!(rendered, format!("- `{hostile}`\n"));
}

#[test]
fn a_backtick_in_catalog_text_cannot_close_the_span() {
    let rendered = markdown(vec![Block::Paragraph(vec![catalog("a ` b ``` c")])]);
    assert_eq!(rendered, "````a ` b ``` c````\n");
    let rendered = markdown(vec![Block::Paragraph(vec![catalog("`edge`")])]);
    assert_eq!(rendered, "`` `edge` ``\n");
    let rendered = markdown(vec![Block::Paragraph(vec![catalog(" padded ")])]);
    assert_eq!(rendered, "`  padded  `\n");
}

#[test]
fn catalog_text_cannot_start_a_line_or_a_cell() {
    let rendered = markdown(vec![Block::Table {
        headers: vec!["Type".to_owned(), "Count".to_owned()],
        numeric: vec![false, true],
        rows: vec![
            vec![vec![catalog("a|b")], vec![text("1")]],
            vec![vec![catalog("a\\|b")], vec![text("2")]],
            vec![
                vec![catalog("line\nbreak\r\n# heading\t|")],
                vec![text("3")],
            ],
        ],
    }]);
    assert_eq!(
        rendered,
        "| Type | Count |\n| --- | ---: |\n\
         | `a\\|b` | 1 |\n\
         | `a\\\\\\|b` | 2 |\n\
         | `line break  # heading \\|` | 3 |\n"
    );
    // Outside a table a pipe is only a pipe.
    let rendered = markdown(vec![Block::Paragraph(vec![catalog("a|b")])]);
    assert_eq!(rendered, "`a|b`\n");
}

#[test]
fn catalog_text_with_nothing_printable_is_named() {
    let rendered = markdown(vec![Block::List(vec![
        vec![catalog("")],
        vec![catalog(" \n ")],
    ])]);
    assert_eq!(rendered, "- (empty)\n- (empty)\n");
}
