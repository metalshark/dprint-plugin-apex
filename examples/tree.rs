fn show(n: tree_sitter::Node, s: &str, i: usize) {
    println!(
        "{:i$}{} {}",
        "",
        n.kind(),
        if n.child_count() == 0 {
            &s[n.byte_range()]
        } else {
            ""
        }
    );
    for c in n.children(&mut n.walk()) {
        show(c, s, i + 1)
    }
}
fn main() {
    let s = std::env::args().nth(1).unwrap();
    show(
        dprint_plugin_apex::parse(&s, &std::env::args().nth(2).unwrap_or_default())
            .unwrap()
            .root_node(),
        &s,
        0,
    );
}
