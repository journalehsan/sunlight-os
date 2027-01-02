#[allow(dead_code)]
#[path = "../../sunlight-libc/src/desktop_apps.rs"]
mod desktop_apps;
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() {
    if cfg!(all(feature = "monitor-icons", not(feature = "icon-viewer"))) {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=../../sunlight-libc/src/desktop_records.rs");
    println!("cargo:rerun-if-changed=../../sunlight-libc/src/desktop_apps.rs");
    let mut lookup = String::from("match id {");
    for (name, source) in desktop_apps::IDENTITIES
        .iter()
        .map(|a| (a.canonical, a.icon_path))
        .chain([(
            "generic",
            "docs/icons/SunlightOS/apps/48/applications-system.svg",
        )])
    {
        let path = format!("../../{source}");
        let arm = if name == "generic" {
            "_".into()
        } else {
            format!("{name:?}")
        };
        lookup.push_str(&format!(
            r#"{arm} => include_bytes!(concat!(env!("OUT_DIR"), "/{name}.tga")),"#
        ));
        println!("cargo:rerun-if-changed={path}");
        if source.ends_with(".tga") {
            fs::copy(path, output.join(format!("{name}.tga"))).unwrap();
            continue;
        }
        let tree =
            usvg::Tree::from_data(&fs::read(path).unwrap(), &usvg::Options::default()).unwrap();
        let mut surface = tiny_skia::Pixmap::new(24, 24).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(24. / tree.size().width(), 24. / tree.size().height()),
            &mut surface.as_mut(),
        );
        let mut bytes = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 0, 24, 0, 32, 40];
        for pixel in surface.pixels() {
            let color = pixel.demultiply();
            bytes.extend([color.blue(), color.green(), color.red(), color.alpha()]);
        }
        fs::write(output.join(format!("{name}.tga")), bytes).unwrap();
    }
    lookup.push('}');
    fs::write(output.join("app_icons.rs"), lookup).unwrap();
}
