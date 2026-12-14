use std::{fmt::Write, path::Path};

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tiled::Loader;

fn load(path: &str) {
    Loader::new().load_tmx_map(path).unwrap();
}

fn bench_loading(c: &mut Criterion) {
    let mut group = c.benchmark_group("load_tmx_map");
    group.bench_function("base64", |b| b.iter(|| load("assets/tiled_base64.tmx")));
    group.bench_function("base64_gzip", |b| {
        b.iter(|| load("assets/tiled_base64_gzip.tmx"))
    });
    group.bench_function("csv", |b| b.iter(|| load("assets/tiled_csv.tmx")));
    group.bench_function("base64_zlib_infinite", |b| {
        b.iter(|| load("assets/tiled_base64_zlib_infinite.tmx"))
    });
    group.finish();
}

fn object_map(object_count: usize, points_per_object: usize) -> String {
    let mut xml = String::from(
        r#"<map version="1.10" orientation="orthogonal" width="1" height="1"
          tilewidth="32" tileheight="32"><objectgroup id="1">"#,
    );
    for id in 1..=object_count {
        let shape = if id % 2 == 0 { "polyline" } else { "polygon" };
        write!(xml, r#"<object id="{id}"><{shape} points=""#).unwrap();
        for vertex in 0..points_per_object {
            if vertex > 0 {
                xml.push(' ');
            }
            let x = vertex as i32 - (points_per_object / 2) as i32;
            write!(xml, "{x}.5,{}", (vertex * 31 + id) % 251).unwrap();
        }
        xml.push_str(r#""/></object>"#);
    }
    xml.push_str("</objectgroup></map>");
    xml
}

fn load_objects(xml: &str) -> tiled::Map {
    Loader::with_reader(|_: &Path| std::io::Result::Ok(xml.as_bytes()))
        .load_tmx_map("objects.tmx")
        .unwrap()
}

fn bench_object_loading(c: &mut Criterion) {
    let mut group = c.benchmark_group("load_tmx_object_points");
    for (case, objects, points) in [
        ("small", 1, 8),
        ("many_short", 128, 16),
        ("few_long", 4, 512),
        ("large", 16, 1024),
    ] {
        let xml = object_map(objects, points);
        group.throughput(Throughput::Elements((objects * points) as u64));
        group.bench_with_input(BenchmarkId::from_parameter(case), &xml, |b, xml| {
            b.iter(|| load_objects(std::hint::black_box(xml)));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_loading, bench_object_loading);
criterion_main!(benches);
