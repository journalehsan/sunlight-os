use compat_windows::{
    bridge,
    preflight::{Image, Symbol},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read(std::env::args_os().nth(1).ok_or("expected PE path")?)?;
    let image = Image::parse(&data)?;
    let mut scratch = vec![0; image.size()];
    let fixes = image.stage(0x140000000, &mut scratch)?;
    let mut rows = Vec::new();
    let count = image.imports(|module, symbol, iat| {
        let status = match bridge::resolve(module, symbol) {
            Ok(_) => format!(
                "prism:{}",
                module.to_ascii_lowercase().trim_end_matches(".dll")
            ),
            Err(bridge::Missing::Export) => "missing export".into(),
            Err(bridge::Missing::Module) => "missing module".into(),
        };
        let name = match symbol {
            Symbol::Name(n) => n.to_owned(),
            Symbol::Ordinal(n) => format!("#{n}"),
        };
        rows.push(format!(
            r#"    ["{module}", "{}", {iat}, "{status}"]"#,
            name.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    })?;
    println!("{{\n  \"stage_base\": 5368709120,\n  \"dir64\": {fixes},\n  \"count\": {count},\n  \"columns\": [\"module\", \"symbol\", \"iat_rva\", \"resolution\"],\n  \"imports\": [\n{}\n  ]\n}}",rows.join(",\n"));
    Ok(())
}
