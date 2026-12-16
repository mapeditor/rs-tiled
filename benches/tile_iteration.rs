use std::{fmt::Write, hint::black_box, io::Cursor, path::Path, time::Duration};

use criterion::{Criterion, criterion_group, criterion_main};
use tiled::{ChunkData, Loader, Map, RenderOrder, TileBounds, TileLayer};

const SIZE: i32 = 128;

fn fixture(infinite: bool, sparse: bool, distant: bool) -> Map {
    let (width, height) = if infinite { (0, 0) } else { (SIZE, SIZE) };
    let mut xml = format!(
        r#"<map version="1.4" orientation="orthogonal" width="{width}" height="{height}"
                tilewidth="8" tileheight="8" infinite="{}">
            <tileset firstgid="1" name="tiles" tilewidth="8" tileheight="8" columns="2"
                     tilecount="2"><image source="tiles.png" width="16" height="8"/></tileset>
            <layer width="{width}" height="{height}"><data encoding="csv">"#,
        u8::from(infinite),
    );
    let write_cells = |xml: &mut String, len: usize| {
        for i in 0..len {
            if i > 0 {
                xml.push(',');
            }
            let gid = if sparse && i % 32 != 0 { 0 } else { 1 + i % 2 };
            write!(xml, "{gid}").unwrap();
        }
    };
    if infinite {
        for y in 0..8 {
            for x in 0..8 {
                let stride = if distant { 4096 } else { 16 };
                let x = (x - 4) * stride;
                let y = (y - 4) * stride;
                write!(xml, r#"<chunk x="{x}" y="{y}" width="16" height="16">"#).unwrap();
                write_cells(&mut xml, 256);
                xml.push_str("</chunk>");
            }
        }
    } else {
        write_cells(&mut xml, (width * height) as usize);
    }
    xml.push_str("</data></layer></map>");
    Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
        .load_tmx_map("generated.tmx")
        .unwrap()
}

#[inline(always)]
fn checksum(x: i32, y: i32, id: u32) -> i64 {
    i64::from(x) + 31 * i64::from(y) + 1 + i64::from(id)
}

fn lookup_scan(layer: &TileLayer<'_>) -> i64 {
    let mut total = 0;
    match layer {
        TileLayer::Finite(layer) => {
            for y in 0..layer.height() as i32 {
                for x in 0..layer.width() as i32 {
                    if let Some(tile) = layer.get_tile(x, y) {
                        total += checksum(x, y, tile.id());
                    }
                }
            }
        }
        TileLayer::Infinite(layer) => {
            for ((cx, cy), chunk) in layer.chunks() {
                let x0 = cx * ChunkData::WIDTH as i32;
                let y0 = cy * ChunkData::HEIGHT as i32;
                for y in 0..ChunkData::HEIGHT as i32 {
                    for x in 0..ChunkData::WIDTH as i32 {
                        if let Some(tile) = chunk.get_tile(x, y) {
                            total += checksum(x0 + x, y0 + y, tile.id());
                        }
                    }
                }
            }
        }
    }
    total
}

fn iterator_scan(layer: &TileLayer<'_>) -> i64 {
    layer
        .tiles()
        .map(|((x, y), tile)| checksum(x, y, tile.id()))
        .sum()
}

fn iterator_loop(layer: &TileLayer<'_>) -> i64 {
    let mut total = 0;
    for ((x, y), tile) in layer.tiles() {
        total += checksum(x, y, tile.id());
    }
    total
}

fn bench_tile_iteration(c: &mut Criterion) {
    for (name, infinite, sparse, distant) in [
        ("finite_dense", false, false, false),
        ("finite_sparse", false, true, false),
        ("infinite_dense_local", true, false, false),
        ("infinite_dense_distant", true, false, true),
        ("infinite_sparse_local", true, true, false),
        ("infinite_sparse_distant", true, true, true),
    ] {
        let map = fixture(infinite, sparse, distant);
        let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
        let expected = lookup_scan(&layer);
        assert_eq!(iterator_scan(&layer), expected);
        assert_eq!(iterator_loop(&layer), expected);
        let mut group = c.benchmark_group(name);
        group.sample_size(25);
        group.warm_up_time(Duration::from_millis(700));
        group.measurement_time(Duration::from_secs(2));
        group.bench_function("lookup", |b| {
            b.iter(|| black_box(lookup_scan(black_box(&layer))))
        });
        group.bench_function("iterator", |b| {
            b.iter(|| black_box(iterator_scan(black_box(&layer))))
        });
        group.bench_function("iterator_loop", |b| {
            b.iter(|| black_box(iterator_loop(black_box(&layer))))
        });
        group.finish();
    }
}

fn viewport_fixture(distant_chunks: usize) -> Map {
    let mut xml = String::from(
        r#"<map version="1.4" orientation="orthogonal" width="0" height="0"
             tilewidth="8" tileheight="8" infinite="1">
        <tileset firstgid="1" name="tiles" tilewidth="8" tileheight="8" columns="1"
                 tilecount="1"><image source="tile.png" width="8" height="8"/></tileset>
        <layer width="0" height="0"><data encoding="csv">"#,
    );
    let cells = "1,".repeat(255) + "1";
    let mut chunk = |x, y| {
        write!(
            xml,
            r#"<chunk x="{x}" y="{y}" width="16" height="16">{cells}</chunk>"#
        )
        .unwrap();
    };
    for y in [-16, 0, 16] {
        for x in [-16, 0, 16] {
            chunk(x, y);
        }
    }
    for i in 0..distant_chunks {
        chunk(4096 + 16 * (i % 64) as i32, 4096 + 16 * (i / 64) as i32);
    }
    xml.push_str("</data></layer></map>");
    Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
        .load_tmx_map("viewport.tmx")
        .unwrap()
}

fn bench_viewport(c: &mut Criterion) {
    let bounds = TileBounds::new((-8, -8), (23, 23));
    let mut group = c.benchmark_group("viewport_32x32");
    group.sample_size(20);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(1));
    for distant in [0, 256, 4096] {
        let map = viewport_fixture(distant);
        let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
        let TileLayer::Infinite(infinite) = &layer else {
            unreachable!();
        };
        let bounded = |layer: &TileLayer<'_>| {
            layer
                .tiles_in(bounds, RenderOrder::RightDown)
                .map(|((x, y), tile)| checksum(x, y, tile.id()))
                .sum::<i64>()
        };
        let iter_loop = |layer: &TileLayer<'_>| {
            let mut total = 0;
            for ((x, y), tile) in layer.tiles_in(bounds, RenderOrder::RightDown) {
                total += checksum(x, y, tile.id());
            }
            total
        };
        assert_eq!(bounded(&layer), iter_loop(&layer));
        group.bench_with_input(
            criterion::BenchmarkId::new("loop", distant),
            &layer,
            |b, l| b.iter(|| black_box(iter_loop(black_box(l)))),
        );
        let point_loop = |layer: &TileLayer<'_>| {
            let mut total = 0;
            for y in bounds.min.1..=bounds.max.1 {
                for x in bounds.min.0..=bounds.max.0 {
                    if let Some(tile) = layer.get_tile(x, y) {
                        total += checksum(x, y, tile.id());
                    }
                }
            }
            total
        };
        assert_eq!(bounded(&layer), point_loop(&layer));
        group.bench_with_input(
            criterion::BenchmarkId::new("points_loop", distant),
            &layer,
            |b, l| b.iter(|| black_box(point_loop(black_box(l)))),
        );
        let whole_filtered = |infinite: &tiled::InfiniteTileLayer<'_>| {
            infinite
                .tiles()
                .filter(|&((x, y), _)| {
                    (bounds.min.0..=bounds.max.0).contains(&x)
                        && (bounds.min.1..=bounds.max.1).contains(&y)
                })
                .map(|((x, y), tile)| checksum(x, y, tile.id()))
                .sum::<i64>()
        };
        let points = |layer: &TileLayer<'_>| {
            (bounds.min.1..=bounds.max.1)
                .flat_map(|y| {
                    (bounds.min.0..=bounds.max.0).filter_map(move |x| {
                        layer.get_tile(x, y).map(|tile| checksum(x, y, tile.id()))
                    })
                })
                .sum::<i64>()
        };
        assert_eq!(layer.tiles_in(bounds, RenderOrder::RightDown).count(), 1024);
        assert_eq!(bounded(&layer), whole_filtered(infinite));
        assert_eq!(bounded(&layer), points(&layer));
        group.bench_with_input(
            criterion::BenchmarkId::new("bounded", distant),
            &layer,
            |b, l| b.iter(|| black_box(bounded(black_box(l)))),
        );
        group.bench_with_input(
            criterion::BenchmarkId::new("point_lookup", distant),
            &layer,
            |b, l| b.iter(|| black_box(points(black_box(l)))),
        );
        group.bench_with_input(
            criterion::BenchmarkId::new("filter_whole_layer", distant),
            infinite,
            |b, l| b.iter(|| black_box(whole_filtered(black_box(l)))),
        );
    }
    group.finish();
}

criterion_group!(benches, bench_tile_iteration, bench_viewport);
criterion_main!(benches);
