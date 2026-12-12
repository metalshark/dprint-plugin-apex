use biome_plugin_sdk::{AnalysisInput, LintHandler, types::LintInfoRequest};
use dprint_core::{
    configuration::{ConfigKeyMap, GlobalConfiguration},
    plugins::{FormatConfigId, NullCancellationToken, SyncFormatRequest, SyncPluginHandler},
};
use dprint_plugin_apex::{Apex, Configuration};
use std::path::Path;

#[test]
fn configuration_and_language_contract() {
    let info = Apex.lint_info(&LintInfoRequest::new(1));
    assert_eq!(info.language_id, "apex");
    assert_eq!(info.languages.len(), 2);
    assert_eq!(info.rules.len(), 6);
    let global = GlobalConfiguration {
        indent_width: Some(4),
        line_width: Some(90),
        ..Default::default()
    };
    let raw: ConfigKeyMap =
        serde_json::from_str(r#"{"indentWidth":3,"formatApexDoc":false,"typo":2}"#).unwrap();
    let result = Apex.resolve_config(raw, &global);
    assert_eq!(
        result.file_matching.file_extensions,
        ["cls", "trigger", "apex", "soql", "sosl"]
    );
    assert_eq!(result.diagnostics[0].property_name, "typo");
    assert_eq!(result.config.indent_width, 3);
    assert_eq!(result.config.line_width, 90);
    assert!(!result.config.format_apex_doc);
    assert!(
        Apex.resolve_config(ConfigKeyMap::new(), &global)
            .diagnostics
            .is_empty()
    );
    let schema = info.options_schema.unwrap();
    let config = serde_json::to_value(Configuration::default()).unwrap();
    for (key, value) in config.as_object().unwrap() {
        assert_eq!(&schema["properties"][key]["default"], value);
    }
}
#[test]
fn host_format_requests() {
    let config = Configuration::default();
    let request = |bytes: Vec<u8>, range| SyncFormatRequest {
        file_path: Path::new("script.apex"),
        file_bytes: bytes,
        config_id: FormatConfigId::from_raw(1),
        config: &config,
        range,
        token: &NullCancellationToken,
    };
    let format = |req| Apex.format(req, |_| unreachable!());
    assert!(format(request(vec![255], None)).is_err());
    assert_eq!(
        format(request(b"Integer a=1;".to_vec(), Some(0..1))).unwrap(),
        None
    );
    let out = format(request(b"Integer a=1;".to_vec(), None))
        .unwrap()
        .unwrap();
    assert_eq!(out, b"Integer a = 1;\n");
    assert_eq!(format(request(out, None)).unwrap(), None);
}
#[test]
fn debug_tree_uses_file_language() {
    let tree = Apex
        .debug_tree(AnalysisInput {
            path: Path::new("test.soql"),
            text: "SELECT Id FROM Account",
            config: &Configuration::default(),
            token: &NullCancellationToken,
        })
        .unwrap();
    assert!(tree.contains("soql_query_body") && tree.contains("select_clause"));
}
