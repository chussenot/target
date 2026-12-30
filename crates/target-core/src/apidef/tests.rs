//! What the fixture `api-definitions` cannot hold or does not need to: the byte-level entry,
//! the size limits, the operation cap, and the corners of each format. The scenarios of the
//! spec are in `tests/api_definitions.rs`.

use serde_json::json;

use super::*;

fn of(definition: &str) -> ApiDefinition {
    record_bytes(definition.as_bytes(), None)
}

fn typed(definition: &str, declared_type: &str) -> ApiDefinition {
    record_bytes(definition.as_bytes(), Some(declared_type))
}

fn open_api(method: &str, path: &str) -> Operation {
    Operation::OpenApi {
        method: method.to_owned(),
        path: path.to_owned(),
    }
}

fn async_api(action: &str, channel: &str) -> Operation {
    Operation::AsyncApi {
        action: action.to_owned(),
        channel: channel.to_owned(),
    }
}

fn grpc(service: &str, method: &str) -> Operation {
    Operation::Grpc {
        service: service.to_owned(),
        method: method.to_owned(),
    }
}

fn graphql(root: &str, field: &str) -> Operation {
    Operation::GraphQl {
        root: root.to_owned(),
        field: field.to_owned(),
    }
}

/// A status other than `parsed` and `partial` has no operation.
fn assert_empty(record: &ApiDefinition, status: ParseStatus) {
    assert_eq!(record.status, status, "{}", record.reason);
    assert!(record.operations.is_empty());
    assert!(!record.reason.is_empty());
}

// ---------------------------------------------------------------------------------------
// Hash, size, and what is not text
// ---------------------------------------------------------------------------------------

#[test]
fn hash_and_size_are_those_of_the_bytes() {
    let record = of("abc");
    assert_eq!(
        record.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(record.bytes, 3);
    // The byte order mark is dropped before parsing; it is part of the bytes all the same.
    let with_mark = record_bytes(
        b"\xef\xbb\xbfopenapi: 3.0.3\npaths: {/a: {get: {}}}\n",
        None,
    );
    assert_eq!(with_mark.bytes, 41);
    assert_eq!(with_mark.status, ParseStatus::Parsed);
    assert_ne!(
        with_mark.sha256,
        of("openapi: 3.0.3\npaths: {/a: {get: {}}}\n").sha256
    );
}

#[test]
fn absent_null_empty_and_blank_are_missing() {
    let empty_hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    for record in [
        record(None, Some("openapi")),
        record(Some(&Value::Null), None),
        record(Some(&json!("")), None),
        record_bytes(b"", None),
    ] {
        assert_empty(&record, ParseStatus::Missing);
        assert_eq!(record.sha256, empty_hash);
        assert_eq!(record.bytes, 0);
        assert_eq!(record.format, DefinitionFormat::Unknown);
    }
    assert_empty(&of(" \n\t\n"), ParseStatus::Missing);
    assert_empty(&record_bytes(b"\xef\xbb\xbf", None), ParseStatus::Missing);
}

#[test]
fn placeholder_object_is_unresolved_and_hashed_as_canonical_json() {
    for key in PLACEHOLDER_KEYS {
        let value = json!({key: "https://specs.corp.invalid/a.yaml"});
        let found = record(Some(&value), Some("openapi"));
        assert_empty(&found, ParseStatus::UnresolvedPlaceholder);
        let canonical = format!("{{\"{key}\":\"https://specs.corp.invalid/a.yaml\"}}");
        assert_eq!(found.sha256, sha256_hex(canonical.as_bytes()));
        assert_eq!(found.bytes, canonical.len() as u64);
        assert!(!found.reason.contains("corp.invalid"));
    }
}

#[test]
fn definition_that_is_not_text_is_invalid() {
    for value in [
        json!(7),
        json!(1.5),
        json!(true),
        json!(["a"]),
        json!({"openapi": "3.0.3"}),
    ] {
        let found = record(Some(&value), None);
        assert_empty(&found, ParseStatus::Invalid);
        assert_eq!(found.sha256.len(), 64);
        assert!(found.bytes > 0);
    }
}

#[test]
fn placeholder_written_as_text_is_unresolved() {
    for definition in [
        "$text: ./openapi.yaml\n",
        "{\"$json\": \"https://specs.corp.invalid/openapi.json\"}",
        "$yaml: ./x.yaml",
        "$openapi: ./x.yaml",
        "$asyncapi: ./x.yaml",
    ] {
        assert_empty(&of(definition), ParseStatus::UnresolvedPlaceholder);
        assert_empty(
            &typed(definition, "grpc"),
            ParseStatus::UnresolvedPlaceholder,
        );
    }
}

#[test]
fn bare_url_or_path_is_unresolved_and_never_fetched() {
    for definition in [
        "https://specs.corp.invalid/openapi.yaml\n",
        "./openapi.yaml",
        "../shared/api.proto",
        "/etc/specs/schema.graphql",
        "openapi.json",
        "definitions/orders.YAML",
    ] {
        for declared_type in [None, Some("grpc"), Some("graphql")] {
            let found = record_bytes(definition.as_bytes(), declared_type);
            assert_empty(&found, ParseStatus::UnresolvedPlaceholder);
            assert!(!found.reason.contains("corp.invalid"));
        }
    }
    // A JSON document that holds a URL is a document.
    let json =
        of("{\"openapi\":\"3.0.3\",\"servers\":[{\"url\":\"https://a.invalid\"}],\"paths\":{}}");
    assert_eq!(json.status, ParseStatus::NoOperations);
}

// ---------------------------------------------------------------------------------------
// Encoding
// ---------------------------------------------------------------------------------------

#[test]
fn bytes_that_are_not_utf8_are_invalid() {
    let latin1 = b"openapi: 3.0.0\ninfo: {title: caf\xe9}\npaths: {/a: {get: {}}}\n";
    let mut utf16 = vec![0xff, 0xfe];
    for unit in "openapi: 3.0.0\npaths: {}\n".encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    let truncated = b"type Query { caf\xc3";
    for (bytes, declared_type) in [
        (&latin1[..], None),
        (&utf16[..], None),
        (&truncated[..], Some("graphql")),
        (&b"\xff\xff\xff"[..], Some("grpc")),
    ] {
        let found = record_bytes(bytes, declared_type);
        assert_empty(&found, ParseStatus::Invalid);
        assert_eq!(found.reason, "the definition is not valid UTF-8");
        assert_eq!(found.bytes, bytes.len() as u64);
        assert_eq!(found.sha256, sha256_hex(bytes));
    }
}

#[test]
fn control_characters_are_invalid_and_never_panic() {
    assert_empty(
        &of("openapi: 3.0.0\n\u{0}\u{1}paths: {}\n"),
        ParseStatus::Invalid,
    );
    assert_empty(&typed("\u{0}\u{1}\u{2}", "grpc"), ParseStatus::Invalid);
    assert_empty(&typed("\u{0}\u{1}\u{2}", "graphql"), ParseStatus::Invalid);
}

// ---------------------------------------------------------------------------------------
// Size limits
// ---------------------------------------------------------------------------------------

#[test]
fn huge_json_or_yaml_is_limit_exceeded_at_16_mib() {
    let head = "openapi: 3.0.3\npaths: {/a: {get: {}}}\nx-pad: \"";
    let fits = format!(
        "{head}{}\"",
        "A".repeat(MAX_STRUCTURED_BYTES - head.len() - 1)
    );
    assert_eq!(fits.len(), MAX_STRUCTURED_BYTES);
    let found = of(&fits);
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    assert_eq!(found.operations, [open_api("GET", "/a")]);

    let beyond = format!("{head}{}\"", "A".repeat(MAX_STRUCTURED_BYTES - head.len()));
    let found = of(&beyond);
    assert_empty(&found, ParseStatus::LimitExceeded);
    assert_eq!(found.bytes, MAX_STRUCTURED_BYTES as u64 + 1);
    assert_eq!(found.sha256, sha256_hex(beyond.as_bytes()));

    let json = format!(
        "{{\"openapi\":\"3.0.3\",\"paths\":{{}},\"x\":\"{}\"}}",
        "A".repeat(MAX_STRUCTURED_BYTES)
    );
    assert_empty(&of(&json), ParseStatus::LimitExceeded);
}

#[test]
fn huge_protobuf_is_limit_exceeded_at_6_mib() {
    let head = "syntax = \"proto3\";\nmessage E {}\nservice S { rpc M(E) returns (E); }\n//";
    let fits = format!("{head}{}", "A".repeat(MAX_PROTOBUF_BYTES - head.len()));
    let found = of(&fits);
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    let beyond = format!("{fits}A");
    let found = of(&beyond);
    assert_empty(&found, ParseStatus::LimitExceeded);
    assert_eq!(found.format, DefinitionFormat::Grpc);
    // The limit is that of the syntax: as much YAML is read.
    let yaml = format!(
        "openapi: 3.0.3\npaths: {{}}\n#{}",
        "A".repeat(MAX_PROTOBUF_BYTES)
    );
    assert_eq!(of(&yaml).status, ParseStatus::NoOperations);
}

#[test]
fn huge_graphql_is_limit_exceeded_at_4_mib() {
    let head = "type Query { a: Int }\n#";
    let fits = format!("{head}{}", "A".repeat(MAX_GRAPHQL_BYTES - head.len()));
    let found = of(&fits);
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    let beyond = format!("{fits}A");
    let found = of(&beyond);
    assert_empty(&found, ParseStatus::LimitExceeded);
    assert_eq!(found.format, DefinitionFormat::Graphql);
}

// ---------------------------------------------------------------------------------------
// Structural limits
// ---------------------------------------------------------------------------------------

fn nested_yaml(depth: usize) -> String {
    format!(
        "openapi: 3.0.3\npaths: {{/a: {{get: {{}}}}}}\nx-deep: {}{}\n",
        "[".repeat(depth),
        "]".repeat(depth)
    )
}

#[test]
fn yaml_nesting_is_read_to_64_levels() {
    // The document is one level itself.
    let found = of(&nested_yaml(MAX_YAML_DEPTH - 1));
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    let found = of(&nested_yaml(MAX_YAML_DEPTH));
    assert_empty(&found, ParseStatus::LimitExceeded);
    assert_eq!(found.reason, "YAML nested deeper than 64 levels");
    // Far deeper, the parser's own nesting limit answers before the budget does.
    for depth in [300, 100_000] {
        assert_empty(&of(&nested_yaml(depth)), ParseStatus::LimitExceeded);
    }
    // Unclosed, and in block style.
    assert_empty(&of(&"[".repeat(200_000)), ParseStatus::LimitExceeded);
    let block: String = (0..200)
        .map(|level| format!("{}a:\n", " ".repeat(level)))
        .collect();
    assert_empty(&of(&block), ParseStatus::LimitExceeded);
}

#[test]
fn deep_json_is_bounded() {
    // Under a key that is not read, depth costs nothing.
    let ignored = format!(
        "{{\"openapi\":\"3.0.3\",\"paths\":{{\"/a\":{{\"get\":{{}}}}}},\"x\":{}{}}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert_eq!(of(&ignored).operations, [open_api("GET", "/a")]);
    // Truncated in the depths: JSON refuses it and so does YAML.
    let unclosed = format!("{{\"openapi\":\"3.0.3\",\"x\":{}", "[".repeat(100_000));
    let found = of(&unclosed);
    assert!(found.operations.is_empty());
    assert!(matches!(
        found.status,
        ParseStatus::LimitExceeded | ParseStatus::Invalid
    ));
}

#[test]
fn yaml_aliases_are_read_to_10_000() {
    let with_aliases = |count: usize| {
        format!(
            "openapi: 3.0.3\nx-a: &a 1\nx-b: [{}]\npaths: {{/a: {{get: {{}}}}}}\n",
            vec!["*a"; count].join(", ")
        )
    };
    // Few aliases to one anchor are ordinary YAML.
    let found = of(&with_aliases(50));
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    assert_empty(
        &of(&with_aliases(MAX_YAML_ALIASES + 1)),
        ParseStatus::LimitExceeded,
    );
}

#[test]
fn alias_bomb_is_limit_exceeded_wherever_it_sits() {
    let mut bomb = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x]\n");
    for level in 1..10 {
        let aliases = vec![format!("*a{}", level - 1); 9].join(", ");
        bomb.push_str(&format!("a{level}: &a{level} [{aliases}]\n"));
    }
    // Under a key that is not read, and under one that is.
    for tail in ["paths: {}\n", "paths:\n  /a: *a9\n"] {
        let definition = format!("openapi: 3.0.3\n{bomb}{tail}");
        assert!(definition.len() < 1000);
        assert_empty(&of(&definition), ParseStatus::LimitExceeded);
    }
    // Many aliases to one large mapping.
    let large: Vec<String> = (0..2000).map(|i| format!("/p{i}: {{get: 1}}")).collect();
    let repeated: String = (0..2000).map(|i| format!("x{i}: *b\n")).collect();
    let quadratic = format!(
        "openapi: 3.0.3\nbig: &b {{{}}}\n{repeated}paths: *b\n",
        large.join(", ")
    );
    assert_empty(&of(&quadratic), ParseStatus::LimitExceeded);
}

#[test]
fn deep_protobuf_is_limit_exceeded() {
    let depth = 10_000;
    let messages: String = (0..depth).map(|i| format!("message M{i} {{")).collect();
    let nested = format!("syntax = \"proto3\";\n{messages}{}", "}".repeat(depth));
    let found = of(&nested);
    assert_empty(&found, ParseStatus::LimitExceeded);
    assert_eq!(found.format, DefinitionFormat::Grpc);
    // Depth the parser has no limit for is an error, not an overflow.
    let options = format!(
        "syntax = \"proto3\";\noption (x) = {}{};",
        "{a ".repeat(depth),
        "}".repeat(depth)
    );
    assert!(of(&options).operations.is_empty());
}

#[test]
fn deep_graphql_is_limit_exceeded() {
    let depth = 10_000;
    for definition in [
        format!(
            "type Query {{ a: {}Int{} }}",
            "[".repeat(depth),
            "]".repeat(depth)
        ),
        format!(
            "type Query {{ a(x: I = {}1{}): Int }}",
            "{a:".repeat(depth),
            "}".repeat(depth)
        ),
    ] {
        let found = of(&definition);
        assert_empty(&found, ParseStatus::LimitExceeded);
        assert_eq!(found.format, DefinitionFormat::Graphql);
    }
}

// ---------------------------------------------------------------------------------------
// The operation cap
// ---------------------------------------------------------------------------------------

fn paths(count: usize) -> String {
    let mut definition = String::from("openapi: 3.0.3\npaths:\n");
    for index in 0..count {
        definition.push_str(&format!("  /p{index:05}:\n    get: {{}}\n"));
    }
    definition
}

#[test]
fn operation_cap_keeps_10_000_and_gives_partial() {
    let at_cap = of(&paths(MAX_OPERATIONS));
    assert_eq!(at_cap.status, ParseStatus::Parsed);
    assert_eq!(at_cap.operations.len(), MAX_OPERATIONS);

    let beyond = of(&paths(MAX_OPERATIONS + 3));
    assert_eq!(beyond.status, ParseStatus::Partial);
    assert_eq!(beyond.operations.len(), MAX_OPERATIONS);
    assert_eq!(
        beyond.reason,
        "skipped: operations beyond the 10,000 kept (3)"
    );
    // The first in canonical order are the ones kept.
    assert_eq!(beyond.operations[0], open_api("GET", "/p00000"));
    assert_eq!(
        beyond.operations[MAX_OPERATIONS - 1],
        open_api("GET", "/p09999")
    );
}

#[test]
fn operation_cap_holds_for_protobuf_and_graphql() {
    let rpcs: String = (0..MAX_OPERATIONS + 1)
        .map(|i| format!("rpc M{i}(E) returns (E);\n"))
        .collect();
    let proto = of(&format!(
        "syntax = \"proto3\";\nmessage E {{}}\nservice S {{\n{rpcs}}}"
    ));
    assert_eq!(proto.status, ParseStatus::Partial);
    assert_eq!(proto.operations.len(), MAX_OPERATIONS);

    let fields: String = (0..MAX_OPERATIONS + 1)
        .map(|i| format!("f{i}: Int\n"))
        .collect();
    let schema = of(&format!("type Query {{\n{fields}}}"));
    assert_eq!(schema.status, ParseStatus::Partial);
    assert_eq!(schema.operations.len(), MAX_OPERATIONS);
}

// ---------------------------------------------------------------------------------------
// OpenAPI and Swagger
// ---------------------------------------------------------------------------------------

#[test]
fn open_api_reads_methods_and_nothing_else() {
    let found = of(concat!(
        "openapi: 3.2.0\n",
        "paths:\n",
        "  /a:\n",
        "    summary: not a method\n",
        "    parameters: []\n",
        "    get: {}\n",
        "    GET: {}\n",
        "    query: {}\n",
        "    additionalOperations:\n",
        "      COPY: {}\n",
        "  x-extension:\n",
        "    get: {}\n",
        "  /null:\n",
        "  /text: nothing\n",
        "  /list: [get]\n",
        "webhooks:\n",
        "  shipped:\n",
        "    post: {}\n",
        "components:\n",
        "  pathItems:\n",
        "    Unused:\n",
        "      delete: {}\n",
    ));
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    assert_eq!(found.format, DefinitionFormat::Openapi);
    assert_eq!(
        found.operations,
        [
            open_api("COPY", "/a"),
            open_api("GET", "/a"),
            open_api("POST", "shipped"),
            open_api("QUERY", "/a"),
        ]
    );
}

#[test]
fn swagger_version_written_as_a_number_is_read() {
    let found = of("swagger: 2.0\npaths:\n  /a: {get: {}, head: {}}\n");
    assert_eq!(found.format, DefinitionFormat::Openapi);
    assert_eq!(
        found.operations,
        [open_api("GET", "/a"), open_api("HEAD", "/a")]
    );
}

#[test]
fn references_and_inner_placeholders_are_skipped_never_followed() {
    let found = of(concat!(
        "openapi: 3.0.3\n",
        "paths:\n",
        "  /a:\n",
        "    $ref: 'https://specs.corp.invalid/a.yaml'\n",
        "    get: {}\n",
        "  /b:\n",
        "    $text: ./b.yaml\n",
        "  /c:\n",
        "    $ref: '#/components/pathItems/C'\n",
        "  /d:\n",
        "    put:\n",
        "      requestBody:\n",
        "        $ref: '#/components/requestBodies/D'\n",
        "components:\n",
        "  pathItems:\n",
        "    C:\n",
        "      delete: {}\n",
    ));
    assert_eq!(found.status, ParseStatus::Partial);
    // A sibling of `$ref` is declared here; what the reference points at is not read, and a
    // reference below an operation hides no operation.
    assert_eq!(
        found.operations,
        [open_api("GET", "/a"), open_api("PUT", "/d")]
    );
    assert_eq!(
        found.reason,
        "skipped: a path item behind `$ref` (2); a path item behind a placeholder (1)"
    );
    assert!(!found.reason.contains("corp.invalid"));
}

#[test]
fn everything_skipped_is_partial_without_operations() {
    let found = of("openapi: 3.0.3\npaths:\n  $ref: ./paths.yaml\n");
    assert_eq!(found.status, ParseStatus::Partial);
    assert!(found.operations.is_empty());
    assert_eq!(
        found.reason,
        "skipped: paths behind a reference or a placeholder (1)"
    );
}

#[test]
fn json_is_read_as_json() {
    let found = of("\u{feff}{\"openapi\":\"3.0.3\",\"paths\":{\"/a\":{\"get\":{},\"post\":{}}}}");
    assert_eq!(
        found.operations,
        [open_api("GET", "/a"), open_api("POST", "/a")]
    );
    // A tab is not YAML indentation: only the JSON reader takes this.
    let tabbed =
        of("{\n\t\"swagger\": \"2.0\",\n\t\"paths\": {\n\t\t\"/a\": {\"get\": {}}\n\t}\n}");
    assert_eq!(tabbed.operations, [open_api("GET", "/a")]);
}

#[test]
fn syntax_errors_duplicate_keys_and_several_documents_are_invalid() {
    for (definition, reason) in [
        (
            "{\"openapi\":\"3.0.0\",\"paths\":{\"/a\":{\"get\"",
            "not valid JSON or YAML",
        ),
        (
            "openapi: 3.0.3\npaths: [unclosed\n",
            "not valid JSON or YAML",
        ),
        (
            "{\"openapi\":\"3.0.0\",\"paths\":{\"/a\":{\"get\":{}},\"/a\":{\"post\":{}}}}",
            "a key is declared twice",
        ),
        (
            "{\"openapi\":\"3.0.0\",\"paths\":{},\"paths\":{\"/a\":{\"post\":{}}}}",
            "a key is declared twice",
        ),
        (
            "openapi: 3.0.3\npaths: {}\nopenapi: 3.1.0\n",
            "a key is declared twice",
        ),
        (
            "---\nopenapi: 3.0.3\npaths: {}\n---\nfoo: bar\n",
            "several YAML documents in one definition",
        ),
    ] {
        let found = of(definition);
        assert_empty(&found, ParseStatus::Invalid);
        assert_eq!(found.reason, reason);
    }
}

#[test]
fn unrecognized_documents_are_unsupported() {
    for definition in [
        "just some words\n",
        "- a\n- list\n",
        "title: no version key\npaths: {/a: {get: {}}}\n",
        // GraphQL introspection JSON, and a tRPC router.
        "{\"data\":{\"__schema\":{\"queryType\":{\"name\":\"Query\"}}}}",
        "export const appRouter = router({ hello: publicProcedure.query(() => 1) });",
        // AsyncAPI 1.
        "asyncapi: 1.2.0\ntopics:\n  orders: {publish: {}}\n",
    ] {
        assert_empty(&of(definition), ParseStatus::UnsupportedFormat);
    }
    let old = of("asyncapi: 1.2.0\ntopics: {}\n");
    assert_eq!(old.format, DefinitionFormat::Asyncapi);
    assert_empty(&typed("router({})", "trpc"), ParseStatus::UnsupportedFormat);
}

// ---------------------------------------------------------------------------------------
// AsyncAPI
// ---------------------------------------------------------------------------------------

#[test]
fn async_api_2_words_the_action_as_the_application_acts() {
    let found = of(concat!(
        "asyncapi: '2.6.0'\n",
        "channels:\n",
        "  in: {publish: {}}\n",
        "  out: {subscribe: {}}\n",
        "  both: {publish: {}, subscribe: {}}\n",
        "  quiet: {description: nothing}\n",
        "  elsewhere: {$ref: ./channel.yaml}\n",
    ));
    assert_eq!(found.format, DefinitionFormat::Asyncapi);
    assert_eq!(found.status, ParseStatus::Partial);
    assert_eq!(found.reason, "skipped: a channel behind `$ref` (1)");
    assert_eq!(
        found.operations,
        [
            async_api("receive", "both"),
            async_api("receive", "in"),
            async_api("send", "both"),
            async_api("send", "out"),
        ]
    );
}

#[test]
fn async_api_3_reads_the_address_of_the_referenced_channel() {
    let found = of(concat!(
        "asyncapi: 3.0.0\n",
        "channels:\n",
        "  withAddress: {address: orders/created}\n",
        "  noAddress: {}\n",
        "  nullAddress: {address: null}\n",
        "  a/b: {address: slashed}\n",
        "  elsewhere: {$ref: ./channel.yaml}\n",
        "operations:\n",
        "  one: {action: receive, channel: {$ref: '#/channels/withAddress'}}\n",
        "  two: {action: send, channel: {$ref: '#/channels/noAddress'}}\n",
        "  three: {action: send, channel: {$ref: '#/channels/nullAddress'}}\n",
        "  four: {action: receive, channel: {$ref: '#/channels/a~1b'}}\n",
        "  remote: {action: send, channel: {$ref: 'https://specs.corp.invalid/c.yaml#/channels/x'}}\n",
        "  unknown: {action: send, channel: {$ref: '#/channels/absent'}}\n",
        "  behind: {action: send, channel: {$ref: '#/channels/elsewhere'}}\n",
        "  odd: {action: publish, channel: {$ref: '#/channels/noAddress'}}\n",
        "  ref: {$ref: ./operation.yaml}\n",
    ));
    assert_eq!(found.status, ParseStatus::Partial);
    assert_eq!(
        found.operations,
        [
            async_api("receive", "orders/created"),
            async_api("receive", "slashed"),
            async_api("send", "noAddress"),
            async_api("send", "nullAddress"),
        ]
    );
    assert_eq!(
        found.reason,
        "skipped: an operation behind `$ref` (1); \
         an operation whose channel is behind `$ref` (1); \
         an operation whose channel is not a channel of the document (2); \
         an operation without a `send` or `receive` action (1)"
    );
}

// ---------------------------------------------------------------------------------------
// protobuf
// ---------------------------------------------------------------------------------------

#[test]
fn protobuf_services_are_qualified_by_the_package() {
    let found = of(concat!(
        "// A comment first.\n",
        "syntax = \"proto3\";\n",
        "package shop.v1;\n",
        "import \"google/protobuf/empty.proto\";\n",
        "service Orders {\n",
        "  rpc Get(google.protobuf.Empty) returns (google.protobuf.Empty);\n",
        "  rpc Watch(stream google.protobuf.Empty) returns (stream google.protobuf.Empty) {}\n",
        "}\n",
    ));
    assert_eq!(found.format, DefinitionFormat::Grpc);
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    // The import is not resolved: the file is read alone.
    assert_eq!(
        found.operations,
        [
            grpc("shop.v1.Orders", "Get"),
            grpc("shop.v1.Orders", "Watch")
        ]
    );
    let bare = typed(
        "service S { rpc M(E) returns (E); }\nmessage E {}\n",
        "grpc",
    );
    assert_eq!(bare.operations, [grpc("S", "M")]);
}

#[test]
fn protobuf_without_a_service_declares_no_operation() {
    let found = of("syntax = \"proto3\";\nmessage Only { string a = 1; }\n");
    assert_empty(&found, ParseStatus::NoOperations);
    assert_eq!(found.format, DefinitionFormat::Grpc);
}

#[test]
fn protobuf_editions_are_unsupported_and_syntax_errors_invalid() {
    for definition in [
        "edition = \"2023\";\nservice S { rpc M(E) returns (E); }\nmessage E {}\n",
        "// header\n/* block\n comment */\nedition=\"2024\";\n",
    ] {
        let found = of(definition);
        assert_empty(&found, ParseStatus::UnsupportedFormat);
        assert_eq!(found.format, DefinitionFormat::Grpc);
    }
    let broken = of("syntax = \"proto3\";\nservice S { rpc M(E) returns }\n");
    assert_empty(&broken, ParseStatus::Invalid);
    assert_eq!(broken.format, DefinitionFormat::Grpc);
    assert_empty(
        &typed("not a proto file at all", "grpc"),
        ParseStatus::Invalid,
    );
}

// ---------------------------------------------------------------------------------------
// GraphQL
// ---------------------------------------------------------------------------------------

#[test]
fn graphql_default_roots_and_extensions() {
    let found = of(concat!(
        "\"\"\"The schema.\"\"\"\n",
        "type Query { a: Int, b(x: Int = 1): [Int!]! }\n",
        "type Mutation { set: Int }\n",
        "type Subscription { changed: Int }\n",
        "extend type Mutation { unset: Int }\n",
        "type Other { notAnOperation: Int }\n",
        "interface Node { id: ID! }\n",
    ));
    assert_eq!(found.format, DefinitionFormat::Graphql);
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    assert_eq!(
        found.operations,
        [
            graphql("Mutation", "set"),
            graphql("Mutation", "unset"),
            graphql("Query", "a"),
            graphql("Query", "b"),
            graphql("Subscription", "changed"),
        ]
    );
}

#[test]
fn graphql_schema_declaration_names_the_roots() {
    let found = typed(
        concat!(
            "schema { query: Root }\n",
            "extend schema { mutation: Changes }\n",
            "type Root { a: Int }\n",
            "type Changes { set: Int }\n",
            // Not roots: the schema declares its own.
            "type Query { ignored: Int }\n",
            "type Subscription { ignored: Int }\n",
        ),
        "graphql",
    );
    assert_eq!(found.status, ParseStatus::Parsed, "{}", found.reason);
    assert_eq!(
        found.operations,
        [graphql("Mutation", "set"), graphql("Query", "a")]
    );
}

#[test]
fn graphql_without_root_fields_declares_no_operation() {
    let found = of("type Product { id: ID! }\nscalar Date\n");
    assert_empty(&found, ParseStatus::NoOperations);
    assert_eq!(found.format, DefinitionFormat::Graphql);
}

#[test]
fn graphql_syntax_errors_are_partial_when_operations_remain() {
    let found = of("type Query { a: Int }\ntype Broken { ??? }\ntype Mutation { set: Int }\n");
    assert_eq!(found.status, ParseStatus::Partial);
    assert!(found.operations.contains(&graphql("Query", "a")));
    assert!(
        found
            .reason
            .starts_with("skipped: a syntax error the parser recovered from (")
    );
    assert!(!found.reason.contains('?'));

    let nothing = typed("this is not a schema {", "graphql");
    assert_empty(&nothing, ParseStatus::Invalid);
    assert_eq!(nothing.format, DefinitionFormat::Graphql);
}

// ---------------------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------------------

#[test]
fn format_is_detected_from_content_whatever_the_declared_type() {
    let open_api_yaml = "# a comment\nopenapi: 3.0.3\npaths: {/a: {get: {}}}\n";
    let proto = "syntax = \"proto3\";\nmessage E {}\nservice S { rpc M(E) returns (E); }\n";
    let schema = "type Query { a: Int }\n";
    for declared_type in [
        None,
        Some("openapi"),
        Some("grpc"),
        Some("graphql"),
        Some("GRPC"),
    ] {
        let found = |definition: &str| record_bytes(definition.as_bytes(), declared_type).format;
        assert_eq!(found(open_api_yaml), DefinitionFormat::Openapi);
        assert_eq!(found(proto), DefinitionFormat::Grpc);
        assert_eq!(found(schema), DefinitionFormat::Graphql);
        assert_eq!(found("{\"swagger\":\"2.0\"}"), DefinitionFormat::Openapi);
    }
}

#[test]
fn declared_type_decides_when_the_content_does_not() {
    // A description first: nothing in the first line tells the syntax.
    let schema = "\"The root.\" type Query { a: Int }\n";
    assert_eq!(typed(schema, "graphql").operations, [graphql("Query", "a")]);
    // Without the type it is read as YAML, which it is not.
    assert_empty(&of(schema), ParseStatus::Invalid);
    // `enum` opens a protobuf file and a GraphQL schema alike.
    let ambiguous = "enum Colour { RED = 0; }\nmessage E {}\nservice S { rpc M(E) returns (E); }\n";
    assert_eq!(typed(ambiguous, "grpc").operations, [grpc("S", "M")]);
}

// ---------------------------------------------------------------------------------------
// The reason, and determinism
// ---------------------------------------------------------------------------------------

#[test]
fn reason_never_quotes_the_definition() {
    const MARK: &str = "zqxjkvmark";
    let definitions = [
        format!("openapi: 3.0.3\npaths:\n  /{MARK}:\n    $ref: ./{MARK}.yaml\n    get: {{}}\n"),
        format!("openapi: 3.0.3\n{MARK}: [unclosed\n"),
        format!("openapi: 3.0.3\n{MARK}: 1\n{MARK}: 2\n"),
        format!("{MARK}: {}{}\n", "[".repeat(80), "]".repeat(80)),
        format!("asyncapi: 1.0.{MARK}\n"),
        format!("{{\"{MARK}\": tru"),
        format!("$text: https://{MARK}.invalid/a.yaml\n"),
        format!("https://{MARK}.invalid/a.yaml"),
        format!("syntax = \"proto3\";\nservice {MARK} {{ rpc {MARK}( }}\n"),
        format!("edition = \"{MARK}\";\n"),
        format!("type Query {{ a: Int }}\ntype {MARK} {{ ??? {MARK} }}\n"),
        format!("type {MARK} {{ {MARK}"),
        format!("{MARK} {MARK} {MARK}"),
        format!("openapi: 3.0.3\npaths: {{}}\n# {MARK}\n"),
    ];
    for definition in &definitions {
        for declared_type in [None, Some("grpc"), Some("graphql")] {
            let found = record_bytes(definition.as_bytes(), declared_type);
            assert!(!found.reason.contains(MARK), "{}", found.reason);
            assert!(found.reason.len() < 200, "{}", found.reason);
            for banned in ["redundant", "alternative", "fallback"] {
                assert!(!found.reason.contains(banned), "{}", found.reason);
            }
        }
    }
}

#[test]
fn same_definition_gives_the_same_record() {
    let definition = "openapi: 3.0.3\npaths:\n  /b: {post: {}, get: {}}\n  /a: {get: {}}\n";
    let first = of(definition);
    assert_eq!(first, of(definition));
    assert_eq!(first, record(Some(&json!(definition)), Some("openapi")));
    // Sorted, as the canonical form of the content wants them.
    let mut sorted = first.operations.clone();
    sorted.sort();
    assert_eq!(first.operations, sorted);
}
