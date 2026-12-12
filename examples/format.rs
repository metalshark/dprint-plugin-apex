use dprint_plugin_apex::{Configuration, format_text};
fn main() {
    let config = Configuration::default();
    let paths: Vec<_> = std::env::args().skip(1).collect();
    for path in &paths {
        let Ok(src) = std::fs::read_to_string(path) else {
            continue;
        };
        let ext = path.rsplit('.').next().unwrap();
        match format_text(&src, ext, &config) {
            Ok(out) => {
                if paths.len() == 1 {
                    print!("{out}")
                }
                if format_text(&out, ext, &config).as_ref() != Ok(&out) {
                    eprintln!("unstable {path}")
                }
            }
            Err(e) => eprintln!("{e} {path}"),
        }
    }
}
