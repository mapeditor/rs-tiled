use std::io::BufReader;
use std::path::Path;

use quick_xml::Reader;

use super::util::parse_root_element;
use crate::{Error, ResourceCache, ResourceReader, Result, Tileset};

pub fn parse_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Tileset> {
    let file = reader
        .read_from(path)
        .map_err(|err| Error::ResourceLoadingError {
            path: path.to_owned(),
            err: Box::new(err),
        })?;
    let mut tileset_parser = Reader::from_reader(BufReader::new(file));
    parse_root_element(&mut tileset_parser, b"tileset", |elem| {
        Tileset::parse_xml(elem, path, reader, cache)
    })
}
