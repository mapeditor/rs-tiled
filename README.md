# rs-tiled
```toml
tiled = "0.16.1"
```

[![Rust](https://github.com/mapeditor/rs-tiled/actions/workflows/rust.yml/badge.svg)](https://github.com/mapeditor/rs-tiled/actions/workflows/rust.yml)
[![Crates.io](https://img.shields.io/crates/v/tiled.svg)](https://crates.io/crates/tiled)
[![Docs Status](https://docs.rs/tiled/badge.svg)](https://docs.rs/tiled)
[![dependency status](https://deps.rs/crate/tiled/latest/status.svg)](https://deps.rs/crate/tiled)

A crate for reading maps and tilesets from the [Tiled Map Editor](http://www.mapeditor.org/) into Rust.
It provides a huge set of features as well as a strong wrapper over internal features such as GIDs.

Documentation is available [on docs.rs](https://docs.rs/tiled/).

The default `xml` feature loads TMX maps, TSX tilesets and TX templates. Enable the `json` Cargo feature
to also read TMJ maps, TSJ tilesets and TJ object templates. All three may use
the `.json` extension. Use `Loader::load_map` or `Loader::load_tileset` for
either format, or `Loader::load_json_map` and `Loader::load_json_tileset` to
read JSON regardless of the extension. External tilesets and templates may use
a different format than the map and are read through the same resource reader
and cache.

For a JSON-only build without `quick-xml`, set `default-features = false` and
`features = ["json"]`. Add `zstd` if you need Zstandard-compressed layers.
If you disable defaults only to avoid `zstd`, use `features = ["xml"]` to keep
XML support.

The JSON reader targets Tiled's current format, not its legacy JSON 1 export
with dictionary-style properties and tiles. JSON class members do not record
their declared types, so the reader infers them from their JSON values. For
example, a file path inside a class is read as a string.

Code contributions are welcome as are bug reports, documentation, suggestions and criticism.

## Example

```rust
use tiled::Loader;

# #[cfg(not(feature = "xml"))] fn main() {}
# #[cfg(feature = "xml")]
fn main() {
    let mut loader = Loader::new();
    let map = loader.load_map("assets/tiled_base64_external.tmx").unwrap();
    println!("{:?}", map);
    println!("{:?}", map.tilesets()[0].get_tile(0).unwrap().probability);
    
    let tileset = loader.load_tileset("assets/tilesheet.tsx").unwrap();
    assert_eq!(*map.tilesets()[0], tileset);
}

```

## FAQ

### When should I use tile data or its wrapper?

Use [`get_tile_data(x, y)`](https://docs.rs/tiled/latest/tiled/struct.FiniteTileLayerData.html#method.get_tile_data)
to read a cell's tile ID and flip flags. Use [`get_tile(x, y)`](https://docs.rs/tiled/latest/tiled/struct.FiniteTileLayer.html#method.get_tile)
when you also need to look up its tileset or tile definition.

### How do I embed a map into my executable? / How do I read a file from anywhere else that isn't the filesystem's OS?
The crate does all of its reading through the `read_from` function of the [`ResourceReader`](https://docs.rs/tiled/latest/tiled/trait.ResourceReader.html) that you create the loader with. By default, this reader is set to [`FilesystemResourceReader`](https://docs.rs/tiled/latest/tiled/struct.FilesystemResourceReader.html) and all files are read through the OS's filesystem. You can however change this.

Here's an example mostly taken from `Loader::with_reader`'s documentation:
```rust,ignore
use tiled::Loader;

let mut loader = Loader::with_reader(
    |path: &std::path::Path| -> std::io::Result<_> {
        if path == std::path::Path::new("/my-map.tmx") {
            Ok(std::io::Cursor::new(include_bytes!("assets/tiled_csv.tmx")))
        } else {
            Err(std::io::ErrorKind::NotFound.into())
        }
    }
);
let map = loader.load_tmx_map("/my-map.tmx")?;
```
If the closure approach confuses you or you need more flexibility, you can always implement [`ResourceReader`](https://docs.rs/tiled/latest/tiled/trait.ResourceReader.html) on your own structure.

### How do I load maps on WebAssembly?
No special Cargo feature is required for WebAssembly. If your maps use Zstandard
compression, enable the `zstd` Cargo feature on the `tiled` dependency. This
builds a C library, so it needs a C compiler that targets WebAssembly, such as
Clang.
When building for WASI (`wasm32-wasip1`) with `zstd` enabled, use the
[WASI SDK](https://github.com/WebAssembly/wasi-sdk) or configure Clang with a
WASI sysroot.

In a browser (`wasm32-unknown-unknown`), the default reader cannot open files.
For bundled maps, use `include_bytes!` with `Loader::with_reader` as above.
For downloaded maps, fetch the map and its external tilesets and templates
before calling the loader. Then supply a reader that looks up their bytes by
path, preserving paths relative to each referring file. The loader reads these
resources synchronously; it records image paths but does not load image data.

On WASI, `Loader::new()` can read files directly from directories the host
grants access to.

### Licences

assets/tilesheet.png by [Buch](https://opengameart.org/content/sci-fi-interior-tiles)

Licenced under MIT
