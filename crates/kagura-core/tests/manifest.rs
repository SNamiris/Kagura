use kagura_core::consts::FORMAT;
use kagura_core::manifest::{
    dumps, encode, metadata_role, parse, parse_document, read_document, references, DocumentFormat,
    MetadataRole, NewlineStyle,
};
use kagura_core::schema::Schemas;
use serde_json::json;
use std::path::Path;

#[test]
fn references_keep_positions_and_repeated_ids_without_treating_paths_as_assets() {
    let asset = json!({
        "song": null,
        "related": ["same", null, "other"],
        "sets": [{"pack": "same"}, {"motion": ["same", "other"], "face": "face-id"}],
        "files": [{"file": "take.vmd"}],
        "preview": ["image.png"]
    });
    let refs: Vec<_> = references(&asset).collect();
    assert_eq!(
        refs,
        [
            ("related[0]".to_owned(), "same"),
            ("related[2]".to_owned(), "other"),
            ("sets[0].pack".to_owned(), "same"),
            ("sets[1].motion[0]".to_owned(), "same"),
            ("sets[1].motion[1]".to_owned(), "other"),
            ("sets[1].face".to_owned(), "face-id"),
        ]
    );
}

#[test]
fn runtime_configs_from_real_assets() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for fixture in ["runtime_character.json", "runtime_stage.json"] {
        let document = read_document(&dir.join(fixture)).unwrap();
        assert_eq!(metadata_role(&document.value), MetadataRole::RuntimeConfig);
    }
}

#[test]
fn content_roles_and_candidate_precedence() {
    use MetadataRole::{Asset, ForeignManifest, SourceJson};
    for value in [
        json!({"schema": null}),
        json!({"classified_by": false}),
        json!({"id": "7000000000000000000000000Z"}),
        json!({"type": "stage", "id": null}),
        json!({"type": "song", "key": null}),
        json!({"key": null, "variants": null}),
        json!({"name": "char:x", "character": {}, "schema": 1, "format": "other"}),
    ] {
        assert_eq!(metadata_role(&value), ForeignManifest, "{value}");
    }
    for value in [
        json!([{"schema": 1}]),
        json!({"id": "80000000000000000000000000"}),
        json!({"id": "0000000000000000000000000I"}),
        json!({"id": "0000000000000000000000000a"}),
        json!({"id": "short"}),
        json!({"format": FORMAT}),
        json!({"type": "model"}),
        json!({"name": "char:x", "character": []}),
        json!({"name": "stage:x", "character": {}}),
    ] {
        assert_eq!(metadata_role(&value), SourceJson, "{value}");
    }
    let incomplete = json!({"schema": 1, "type": "model", "format": FORMAT});
    assert_eq!(metadata_role(&incomplete), Asset);
    assert!(!Schemas::load()
        .unwrap()
        .validate_asset(&incomplete, 8)
        .unwrap()
        .is_empty());
}

#[test]
fn bom_order_unicode_and_numbers() {
    let text = "{\n  \"z\": 1.0,\n  \"a\": \"日本語😀\",\n  \"other\": []\n}\n";
    let bytes = [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat();
    assert_eq!(dumps(&parse(&bytes).unwrap()).unwrap(), text);
    assert!(parse(&[0xff]).is_err());
    let exponent = parse(b"1e-05").unwrap();
    let written = dumps(&exponent).unwrap();
    println!(
        "1e-05 => {}; 1.0 => {}",
        written.trim_end(),
        dumps(&json!(1.0)).unwrap().trim_end()
    );
    assert_eq!(parse(written.as_bytes()).unwrap(), exponent);
}

#[test]
fn preserves_crlf_lf_and_escaped_line_breaks() {
    let lf = "{\n  \"name\": \"a\\r\\nb\\nc\"\n}\n";
    let crlf = lf.replace('\n', "\r\n");
    for (text, style) in [(lf, NewlineStyle::Lf), (crlf.as_str(), NewlineStyle::Crlf)] {
        let document = parse_document(text.as_bytes()).unwrap();
        assert_eq!(document.format.newline, style);
        assert!(!document.format.bom);
        let encoded = encode(&document.value, document.format).unwrap();
        assert_eq!(encoded.bytes, text.as_bytes());
        assert!(!encoded.normalized_newlines);
    }
}

#[test]
fn no_line_breaks_and_new_files_use_lf() {
    let document = parse_document(b"{}").unwrap();
    assert_eq!(document.format.newline, NewlineStyle::Lf);
    let encoded = encode(&document.value, document.format).unwrap();
    assert_eq!(encoded.bytes, b"{}\n");
    assert!(!encoded.normalized_newlines);

    let encoded = encode(&document.value, DocumentFormat::default()).unwrap();
    assert_eq!(encoded.bytes, b"{}\n");
    assert!(!encoded.normalized_newlines);
}

#[test]
fn retains_bom_after_edit() {
    let original = b"\xef\xbb\xbf{\r\n  \"x\": 1\r\n}\r\n";
    let mut document = parse_document(original).unwrap();
    assert!(document.format.bom);
    let encoded = encode(&document.value, document.format).unwrap();
    assert_eq!(encoded.bytes, original);
    assert!(!encoded.normalized_newlines);

    document.value["x"] = json!(2);
    let encoded = encode(&document.value, document.format).unwrap();
    assert_eq!(encoded.bytes, b"\xef\xbb\xbf{\r\n  \"x\": 2\r\n}\r\n");
}

#[test]
fn mixed_line_breaks_use_majority_and_default_on_ties() {
    let lf = b"{\n  \"x\": 1\n}\n".as_slice();
    let crlf = b"{\r\n  \"x\": 1\r\n}\r\n".as_slice();
    for (raw, lf_count, crlf_count, expected) in [
        ("{\r\n  \"x\": 1\n}\n", 2, 1, lf),
        ("{\n  \"x\": 1\r\n}\r\n", 1, 2, crlf),
        ("{\n  \"x\": 1\r\n}", 1, 1, lf),
    ] {
        let document = parse_document(raw.as_bytes()).unwrap();
        assert_eq!(
            document.format.newline,
            NewlineStyle::Mixed {
                lf: lf_count,
                crlf: crlf_count
            }
        );
        let encoded = encode(&document.value, document.format).unwrap();
        assert_eq!(encoded.bytes, expected);
        assert!(encoded.normalized_newlines);
        let reread = parse_document(&encoded.bytes).unwrap();
        assert_eq!(reread.value, document.value);
        assert!(!encode(&reread.value, reread.format).unwrap().normalized_newlines);
    }
}
