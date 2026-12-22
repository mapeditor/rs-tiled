use std::{io::BufReader, path::Path, sync::Arc};

use quick_xml::Reader;

use super::util::{XmlElement, parse_root_element, parse_tag};
use crate::{
    EmbeddedParseResultType, Error, MapTilesetGid, ObjectData, ResourceCache, ResourceReader,
    Result, Template, Tileset,
};

pub(crate) fn parse_template(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Template>> {
    let file = reader
        .read_from(path)
        .map_err(|err| Error::ResourceLoadingError {
            path: path.to_owned(),
            err: Box::new(err),
        })?;

    let mut template_parser = Reader::from_reader(BufReader::new(file));
    parse_root_element(&mut template_parser, b"template", |elem| {
        parse_external_template(elem, path, reader, cache)
    })
}

fn parse_external_template<R: std::io::BufRead>(
    elem: XmlElement<'_, R>,
    template_path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Template>> {
    let mut object = Option::None;
    let mut tileset = None;
    let mut tileset_gid: Vec<MapTilesetGid> = vec![];

    parse_tag!(elem, {
        "object" => |elem| {
            object = Some(ObjectData::new(elem, Some(&tileset_gid), tileset.clone(), template_path.parent().ok_or(Error::PathIsNotFile)?, reader, cache)?);
            Ok(())
        },
        "tileset" => |elem| {
            let res = Tileset::parse_xml_in_map(elem, template_path, reader, cache)?;
            match res.result_type {
                EmbeddedParseResultType::ExternalReference { tileset_path } => {
                    tileset = Some(crate::parse::external_tileset(&tileset_path, reader, cache)?);
                }
                EmbeddedParseResultType::Embedded { tileset: embedded_tileset } => {
                    tileset = Some(Arc::new(*embedded_tileset));
                },
            };
            tileset_gid.push(MapTilesetGid {
                tileset: tileset.clone().unwrap(),
                first_gid: res.first_gid,
            });
            Ok(())
        },
    });

    let object = object.ok_or(Error::TemplateHasNoObject)?;

    Ok(Arc::new(Template {
        source: template_path.to_owned(),
        tileset,
        object,
    }))
}
