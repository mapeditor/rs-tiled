use std::path::PathBuf;

use tiled::Loader;

fn main() {
    let mut loader = Loader::new();

    let map_path = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/tiled_base64_zlib.tmx");
    let map = loader.load_tmx_map(map_path).unwrap();

    for layer in map.layers() {
        print!("Layer \"{}\":\n\t", layer.name);

        match layer.layer_type() {
            tiled::LayerType::Tiles(layer) => {
                println!("Tile layer with {} occupied cells", layer.tiles().count())
            }
            tiled::LayerType::Objects(layer) => {
                println!("Object layer with {} objects", layer.objects().len())
            }
            tiled::LayerType::Image(layer) => {
                println!(
                    "Image layer with {}",
                    match &layer.image {
                        Some(img) =>
                            format!("an image with source = {}", img.source.to_string_lossy()),
                        None => "no image".to_owned(),
                    }
                )
            }
            tiled::LayerType::Group(layer) => {
                println!("Group layer with {} sublayers", layer.layers().len())
            }
        }
    }
}
