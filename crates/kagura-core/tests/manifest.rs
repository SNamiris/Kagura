use kagura_core::manifest::{encode, parse_document, references, NewlineStyle};
use serde_json::json;

#[test]
fn repeated_references_keep_their_field_positions() {
    let asset = json!({
        "related": ["same", "other"],
        "sets": [{"pack": "same"}, {"motion": ["same", "other"], "face": "face-id"}],
        "files": [{"file": "take.vmd"}],
        "preview": ["image.png"]
    });
    let refs: Vec<_> = references(&asset).collect();
    assert_eq!(
        refs,
        [
            ("related[0]".to_owned(), "same"),
            ("related[1]".to_owned(), "other"),
            ("sets[0].pack".to_owned(), "same"),
            ("sets[1].motion[0]".to_owned(), "same"),
            ("sets[1].motion[1]".to_owned(), "other"),
            ("sets[1].face".to_owned(), "face-id"),
        ]
    );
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
fn retains_bom_after_edit() {
    let original = b"\xef\xbb\xbf{\r\n  \"rating\": 1\r\n}\r\n";
    let mut document = parse_document(original).unwrap();
    document.value["rating"] = json!(2);
    let encoded = encode(&document.value, document.format).unwrap();
    assert_eq!(encoded.bytes, b"\xef\xbb\xbf{\r\n  \"rating\": 2\r\n}\r\n");
}

#[test]
fn normalizes_mixed_newlines_on_save() {
    let document = parse_document(b"{\r\n  \"rating\": 1\n}\n").unwrap();
    let encoded = encode(&document.value, document.format).unwrap();
    assert!(encoded.normalized_newlines);
    assert_eq!(encoded.bytes, b"{\n  \"rating\": 1\n}\n");
}
