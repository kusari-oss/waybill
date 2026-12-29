# Spec 2025: the layer rule (Principle VI), against waybill-cli/tests/crate_layers.rs.
T = ["-p", "waybill", "--test", "it", "-E", "test(/^crate_layers::/)"]
R = "waybill-cli/tests/crate_layers.rs"
D = "docs/architecture/crates.md"
M = [
    ("sideways: a same-layer dependency passes", R, "(Some(f), Some(t)) if t <= f =>", "(Some(f), Some(t)) if t < f =>", T),
    ("upward: any layer passes", R, "(Some(f), Some(t)) if t <= f =>", "(Some(f), Some(t)) if false && t <= f =>", T),
    ("tooling: depending on xtask passes", R, "(_, None) if layers.contains_key(to) =>", "(_, None) if false =>", T),
    ("unlisted: a crate missing from the table passes", R, 'bad.push(format!("{name} is not in docs/architecture/crates.md\'s table"));', "let _ = name;", T),
    ("table: waybill-common moves up beside the cli", D, "waybill-common\t7\n", "waybill-common\t1\n", T),
]
