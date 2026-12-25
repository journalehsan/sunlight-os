use resvg::{tiny_skia, usvg};

pub fn raster(source: &[u8], size: u32, mono: bool) -> Vec<u8> {
    let tree = usvg::Tree::from_data(source, &usvg::Options::default()).unwrap();
    let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
    let side = size as f32;
    let width = tree.size().width();
    let height = tree.size().height();
    let scale = side / width.max(height);
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (side - width * scale) / 2.,
        (side - height * scale) / 2.,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    if mono {
        return pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect();
    }
    pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}
