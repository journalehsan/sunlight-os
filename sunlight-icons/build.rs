use fontdue::{Font, FontSettings};
mod raster;
use raster::raster;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    env,
    fmt::Write,
    fs,
    path::PathBuf,
};

fn mask(font: &Font, code: u32, size: usize) -> Vec<u8> {
    let glyph = char::from_u32(code).unwrap();
    assert!(font.lookup_glyph_index(glyph) != 0, "missing {code:x}");
    let (metrics, alpha) = font.rasterize(glyph, size as f32);
    assert!(
        metrics.width <= size && metrics.height <= size,
        "oversize {code:x}"
    );
    let mut pixels = vec![0; size * size];
    for (row, coverage) in alpha.chunks_exact(metrics.width).enumerate() {
        let start = (row + (size - metrics.height) / 2) * size + (size - metrics.width) / 2;
        pixels[start..start + metrics.width].copy_from_slice(coverage);
    }
    pixels
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=sources.sha256");
    let viewer = cfg!(feature = "viewer");
    let gallery = cfg!(feature = "gallery");
    let hashes: HashMap<_, _> = include_str!("sources.sha256")
        .lines()
        .map(|line| {
            let (digest, path) = line.split_once("  ").unwrap();
            (path, digest)
        })
        .collect();
    let read = |path: &str| {
        println!("cargo:rerun-if-changed=../{path}");
        let data = fs::read(format!("../{path}")).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&data)),
            hashes[path],
            "{path}"
        );
        data
    };
    for path in [
        "sunlight-icons/mapping.lock",
        "sunlight-icons/symbols.txt",
        "sunlight-icons/colors.txt",
        "docs/icons/SunlightOS/index.theme",
    ] {
        read(path);
    }
    let fonts = viewer.then(|| {
        [
            "Material-Icons/MaterialIcons-Regular",
            "material-symbols/MaterialSymbolsOutlined",
        ]
        .map(|name| {
            Font::from_bytes(
                read(&format!("assets/fonts/{name}.ttf")),
                FontSettings::default(),
            )
            .unwrap()
        })
    });
    let sizes = [12, 14, 16, 18, 20, 24, 32, 48];
    let mut required = HashSet::new();
    let mut identities = HashSet::new();
    println!("cargo:rerun-if-changed=packs/monitor.txt");
    let files = cfg!(feature = "files");
    println!("cargo:rerun-if-changed=packs/files.txt");
    let declaration = if files {
        include_str!("packs/files.txt")
    } else {
        include_str!("packs/monitor.txt")
    };
    println!("cargo:rerun-if-changed=packs/vortex.txt");
    let vortex = if cfg!(feature = "vortex") {
        include_str!("packs/vortex.txt")
    } else {
        ""
    };
    println!("cargo:rerun-if-changed=packs/rabbit.txt");
    println!("cargo:rerun-if-changed=packs/edit.txt");
    let edit = if cfg!(feature = "edit") {
        include_str!("packs/edit.txt")
    } else {
        ""
    };
    println!("cargo:rerun-if-changed=packs/terminal.txt");
    let terminal = if cfg!(feature = "terminal") {
        include_str!("packs/terminal.txt")
    } else {
        ""
    };
    let rabbit = if cfg!(feature = "rabbit") {
        include_str!("packs/rabbit.txt")
    } else {
        ""
    };
    println!("cargo:rerun-if-changed=packs/wiseowl.txt");
    let owl = if cfg!(feature = "wiseowl") {
        include_str!("packs/wiseowl.txt")
    } else {
        ""
    };
    for line in declaration
        .lines()
        .chain(vortex.lines())
        .chain(rabbit.lines())
        .chain(terminal.lines())
        .chain(edit.lines())
        .chain(owl.lines())
    {
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        for id in fields {
            if matches!(kind, "Applications" | "MIME" | "Places" | "Devices") {
                assert!(identities.insert((kind, id)));
            } else {
                let size = kind.parse::<u32>().unwrap();
                assert!(sizes.contains(&size));
                required.insert((id, size));
            }
        }
    }
    if cfg!(any(feature = "wiseowl", feature = "monitor-owl")) {
        identities.insert(("Applications", "wiseowl"));
    }
    if files && std::env::var("SUNLIGHT_FILES_ICON_BENCH").as_deref() == Ok("1") {
        required.insert(("SaveAs", 24));
    }
    println!("cargo:rerun-if-env-changed=SUNLIGHT_FILES_ICON_BENCH");
    let mut bytes = Vec::new();
    let mut offsets = HashMap::new();
    let mut pack = |pixels: Vec<u8>, size: u32, stride: usize| {
        assert_eq!(pixels.len(), (size * size) as usize * stride);
        assert!(
            pixels
                .iter()
                .skip(stride - 1)
                .step_by(stride)
                .any(|alpha| *alpha != 0),
            "empty mask"
        );
        *offsets
            .entry((stride, Sha256::digest(&pixels)))
            .or_insert_with(|| {
                let start = bytes.len();
                bytes.extend(pixels);
                start
            })
    };
    let mut variants = String::new();
    let mut entries = String::new();
    let mut manifest = String::new();
    let mut bindings = String::new();
    let mut lookup = String::new();
    for line in include_str!("mapping.lock").lines() {
        let [id, category, name, regular, outlined, tabler]: [&str; 6] = line
            .split_whitespace()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        write!(variants, "{id},").unwrap();
        assert_ne!(tabler, "-", "missing {id}");
        let codes = if viewer {
            [regular, outlined].map(|value| u32::from_str_radix(value, 16).unwrap())
        } else {
            [0; 2]
        };
        let material = if viewer { name } else { "" };
        let mut svg = None;
        for size in sizes {
            let selected = required.remove(&(id, size));
            if selected {
                write!(bindings, "pub const {id}_{size}:Symbol=Symbol::{id};").unwrap();
                write!(manifest, "(Symbol::{id},{size}),").unwrap();
            }
            if !viewer && !(gallery && size == 24) && !selected {
                continue;
            }
            let source = svg.get_or_insert_with(|| {
                if tabler == "sunlight-save-as" {
                    read("sunlight-icons/extensions/save-as.svg")
                } else {
                    read(&format!("sunlight-icons/tabler/{tabler}.svg"))
                }
            });
            let offset = pack(raster(source, size, true), size, 1);
            writeln!(lookup, "(Symbol::{id},Provider::Tabler,{size})=>{offset},").unwrap();
            if let Some(fonts) = &fonts {
                for (index, provider) in ["Regular", "Outlined"].iter().enumerate() {
                    if codes[index] == 0 {
                        continue;
                    }
                    let offset = pack(mask(&fonts[index], codes[index], size as usize), size, 1);
                    writeln!(
                        lookup,
                        "(Symbol::{id},Provider::{provider},{size})=>{offset},"
                    )
                    .unwrap();
                }
            }
        }
        writeln!(entries,"Entry{{symbol:Symbol::{id},id:{id:?},category:{category:?},material:{material:?},tabler:{tabler:?},codes:{codes:?}}},").unwrap();
    }
    assert!(required.is_empty(), "unknown symbols {required:?}");
    let mut colors = String::new();
    let mut unique = HashSet::new();
    for line in include_str!("colors.txt").lines() {
        let mut fields = line.split_whitespace();
        let category = fields.next().unwrap();
        let directory = fields.next().unwrap();
        for entry in fields {
            let (name, alias) = entry.split_once(':').unwrap_or((entry, ""));
            for key in [name, alias] {
                assert!(key.is_empty() || unique.insert((category, key)));
            }
            let selected =
                identities.remove(&(category, if alias.is_empty() { name } else { alias }));
            let monitor = !files && selected;
            if !selected && !gallery && !viewer && !(category == "MIME" && alias == "file") {
                continue;
            }
            let path = format!("{directory}/{name}.svg");
            let svg = read(&format!("docs/icons/SunlightOS/{path}"));
            let starts = sizes.map(|size| {
                if viewer
                    || size == 24
                    || (selected
                        && size == 48
                        && (files || (cfg!(feature = "wiseowl") && alias == "wiseowl")))
                {
                    pack(raster(&svg, size, false), size, 4)
                } else {
                    usize::MAX
                }
            });
            writeln!(colors,"ColorIcon{{category:{category:?},name:{name:?},alias:{alias:?},path:{path:?},starts:{starts:?},monitor:{monitor}}},").unwrap();
        }
    }
    assert!(identities.is_empty(), "unknown identities {identities:?}");
    let consumer = if files { "files" } else { "monitor" };
    fs::write(out.join("atlas.bin"), bytes).unwrap();
    fs::write(out.join("catalog.rs"),format!("#[derive(Debug,Clone,Copy,PartialEq,Eq)] pub enum Symbol{{{variants}}}
    pub static SYMBOLS:&[Entry]=&[{entries}];pub static COLORS:&[ColorIcon]=&[{colors}];pub const SIZES:[u32;8]={sizes:?};
    #[allow(non_upper_case_globals)] pub mod {consumer} {{ use super::Symbol; {bindings} }}
    pub const MONITOR:&[(Symbol,u32)]=&[{manifest}];
    fn offset(symbol:Symbol,provider:Provider,size:u32)->Option<usize>{{Some(match (symbol,provider,size){{{lookup}_=>return None}})}}")).unwrap();
}
