//! Line-delimited JSON adapter used by scripts/jorje/compare.py.
use dprint_plugin_apex::{Configuration, format_text, parse};
use std::io::{self, BufRead};

fn grouping(expr: &str) -> &'static str {
    let tree = parse(&format!("return {expr};"), "apex").unwrap();
    let root = tree.root_node();
    if root.has_error() {
        return "unparsed";
    }
    let Some(binary) = root.named_child(0).and_then(|n| n.named_child(0)) else {
        return "unparsed";
    };
    if binary.kind() != "binary_expression" {
        return "unparsed";
    }
    match binary.child_by_field_name("left").map(|n| n.kind()) {
        Some("binary_expression") => "left",
        Some("identifier") => "right",
        _ => "unparsed",
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let (ext, src): (String, String) = serde_json::from_str(&line.unwrap()).unwrap();
        if ext == "expression" {
            println!("{}", serde_json::to_string(grouping(&src)).unwrap());
            continue;
        }
        let accepted = parse(&src, &ext).is_ok_and(|t| !t.root_node().has_error());
        let result = format_text(&src, &ext, &Configuration::default());
        println!("{}", serde_json::to_string(&(accepted, result)).unwrap());
    }
}
