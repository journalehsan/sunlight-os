use std::{
    env, fs,
    path::{Component, Path, PathBuf},
};

fn main() {
    if env::var_os("CARGO_FEATURE_SUNLIGHTOS").is_none() {
        return;
    }
    let root = Path::new("../docs/wiseowl/informations")
        .canonicalize()
        .unwrap();
    let manifest = root.join("qualification.tsv");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let mut generated = format!("const QUALIFICATION: &str = include_str!({manifest:?});\n");
    generated.push_str("const QUALIFIED_DOCUMENTS: &[(&str, &[u8])] = &[\n");
    for line in fs::read_to_string(&manifest)
        .unwrap()
        .lines()
        .map(str::trim)
    {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        let [_, relative, status] = fields.as_slice() else {
            panic!("invalid qualification record: {line}");
        };
        match *status {
            "qualified" | "qualified_with_warnings" => {}
            "needs_revision" | "rejected" => continue,
            _ => panic!("invalid qualification status: {line}"),
        }
        let relative_path = Path::new(relative);
        assert!(relative_path
            .components()
            .all(|part| matches!(part, Component::Normal(_))));
        let absolute = root.join(relative_path);
        assert!(absolute.canonicalize().unwrap().starts_with(&root));
        println!("cargo:rerun-if-changed={}", absolute.display());
        generated.push_str(&format!(
            "    ({relative:?}, include_bytes!({absolute:?})),\n"
        ));
    }
    generated.push_str("];\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("qualified_knowledge.rs"), generated).unwrap();
}
