//! Renders an SVG to a PNG that keeps its transparency.
//!
//!   cargo run --example render_icon -- <in.svg> <out.png> <size>
//!
//! scripts/package-macos.sh --icon uses it for the .icns and the embedded PNGs.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, size] = args.as_slice() else {
        eprintln!("usage: render_icon <in.svg> <out.png> <size>");
        std::process::exit(2);
    };
    let size: u32 = size.parse().expect("size is a number of pixels");
    let svg = std::fs::read(input).expect("can read the SVG");
    let tree = resvg::usvg::Tree::from_data(
        &svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("the SVG parses");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).expect("size is not zero");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.save_png(output).expect("can write the PNG");
}
