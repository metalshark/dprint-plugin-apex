//! Opt-in comparison against prettier-plugin-apex-imo. See docs/apexdoc-review.md.
use dprint_plugin_apex::{Configuration, apexdoc::ApexDoc, format_text};
use std::{env, fs, path::PathBuf};

// Include the indentation of each opening delimiter. These fixtures have no
// ApexDoc delimiters inside string literals.
fn comments(mut source: &str) -> Vec<&str> {
    let mut result = Vec::new();
    while let Some(start) = source.find("/**") {
        let end = start + source[start..].find("*/").unwrap() + 2;
        let line = source[..start].rfind('\n').map_or(0, |i| i + 1);
        result.push(&source[line..end]);
        source = &source[end..];
    }
    result
}

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).expect("Pass tests/__fixtures__"));
    let mut paths = fs::read_dir(root)
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    println!("fixture\tmatch\tfile\tpreserve\tstable\tdisabled");
    for path in paths {
        let name = path.file_name().unwrap().to_str().unwrap();
        let snippet = name.starts_with("formatcodeblock-");
        let fragment = name.starts_with("block-comment-");
        if !(snippet
            || fragment
            || name.starts_with("apexdoc-")
            || name == "annotation-apexdoc-code")
            || !path.join("output.cls").exists()
        {
            continue;
        }
        let mut input = fs::read_to_string(path.join("input.cls")).unwrap();
        let expected = fs::read_to_string(path.join("output.cls")).unwrap();
        if fragment && !expected.trim_start().starts_with("/**") {
            continue;
        }
        if snippet {
            input = format!(
                "public class Test {{\n  /**\n   * Example method.\n   * {{@code {} }}\n   */\n  public void method() {{}}\n}}\n",
                input.trim()
            );
        }
        let config = Configuration {
            indent_width: if name == "apexdoc-inner-class-odd-indent" {
                3
            } else {
                2
            },
            line_width: 80,
            ..Default::default()
        };
        let format = |s, format_apex_doc| {
            format_text(
                s,
                "cls",
                &Configuration {
                    format_apex_doc,
                    ..config
                },
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        let output = format(&input, true);
        let actual = comments(&output);
        let matches = if snippet {
            let doc = ApexDoc::parse(actual[0].trim()).unwrap();
            doc.inline.len() == 1
                && doc.inline[0].closed
                && doc.inline[0].content.trim() == expected.trim()
        } else if name == "apexdoc-regular-comment" {
            output == expected
        } else {
            !actual.is_empty() && actual == comments(&expected)
        };
        let (file, preserve) = if snippet || fragment {
            ("-".into(), "-".into())
        } else {
            let again = format(&expected, true);
            let preserved = if name == "apexdoc-regular-comment" {
                again == expected
            } else {
                comments(&again) == comments(&expected)
            };
            ((output == expected).to_string(), preserved.to_string())
        };
        let stable = format(&output, true) == output;
        let disabled = comments(&input) == comments(&format(&input, false));
        println!("{name}\t{matches}\t{file}\t{preserve}\t{stable}\t{disabled}");
    }
}
