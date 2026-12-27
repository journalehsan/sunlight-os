use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() {
    if cfg!(all(feature = "monitor-icons", not(feature = "icon-viewer"))) {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, source) in [
        ("terminal", "apps/48/utilities-terminal"),
        ("tasks", "apps/48/ksysguard"),
        ("files", "places/16/system-file-manager"),
        ("melody-mina", "mimetypes/32/audio-x-generic"),
        ("wiseowl", "apps/scalable/wise-owl"),
        ("settings", "apps/48/preferences-system"),
        ("calculator", "apps/48/accessories-calculator"),
        ("sunlight-edit", "apps/48/accessories-text-editor"),
        ("generic", "apps/48/applications-system"),
    ] {
        let path = format!("../../docs/icons/SunlightOS/{source}.svg");
        println!("cargo:rerun-if-changed={path}");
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
}
