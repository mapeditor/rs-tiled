use std::io::Read;

use base64::Engine;

#[cfg(feature = "xml")]
use crate::{
    CsvDecodingError,
    parse::xml::util::{XmlElement, read_text_or_cdata},
};
use crate::{Error, LayerTileData, MapTilesetGid, Result};

#[cfg(feature = "xml")]
pub(crate) fn parse_data_line<R: std::io::BufRead>(
    encoding: Option<String>,
    compression: Option<String>,
    elem: XmlElement<'_, R>,
    tilesets: &[MapTilesetGid],
) -> Result<Vec<Option<LayerTileData>>> {
    read_text_or_cdata(elem, |text| {
        decode_text(text, encoding.as_deref(), compression.as_deref(), tilesets)
    })
}

pub(crate) fn decode_text(
    text: &str,
    encoding: Option<&str>,
    compression: Option<&str>,
    tilesets: &[MapTilesetGid],
) -> Result<Vec<Option<LayerTileData>>> {
    match (encoding, compression) {
        #[cfg(feature = "xml")]
        (Some("csv"), None) => decode_csv(text, tilesets),

        (Some("base64"), None) => parse_base64(text).and_then(|v| convert_to_tiles(&v, tilesets)),
        (Some("base64"), Some("zlib")) => parse_base64(text)
            .and_then(|data| process_decoder(Ok(flate2::bufread::ZlibDecoder::new(&data[..]))))
            .and_then(|v| convert_to_tiles(&v, tilesets)),
        (Some("base64"), Some("gzip")) => parse_base64(text)
            .and_then(|data| process_decoder(Ok(flate2::bufread::GzDecoder::new(&data[..]))))
            .and_then(|v| convert_to_tiles(&v, tilesets)),
        #[cfg(feature = "zstd")]
        (Some("base64"), Some("zstd")) => parse_base64(text)
            .and_then(|data| process_decoder(zstd::stream::read::Decoder::with_buffer(&data[..])))
            .and_then(|v| convert_to_tiles(&v, tilesets)),

        _ => Err(Error::InvalidEncodingFormat {
            encoding: encoding.map(str::to_owned),
            compression: compression.map(str::to_owned),
        }),
    }
}

fn parse_base64(text: &str) -> Result<Vec<u8>> {
    base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::general_purpose::PAD,
    )
    .decode(text.trim().as_bytes())
    .map_err(Error::Base64DecodingError)
}

fn process_decoder(decoder: std::io::Result<impl Read>) -> Result<Vec<u8>> {
    decoder
        .and_then(|mut decoder| {
            let mut data = Vec::new();
            decoder.read_to_end(&mut data)?;
            Ok(data)
        })
        .map_err(Error::DecompressingError)
}

#[cfg(feature = "xml")]
fn decode_csv(text: &str, tilesets: &[MapTilesetGid]) -> Result<Vec<Option<LayerTileData>>> {
    let mut tiles = Vec::new();
    // The single-element array benchmarks faster for short tile IDs
    for v in text.split([',']) {
        // Most fields in Tiled's CSV output have no surrounding whitespace
        match v.parse().or_else(|_| v.trim().parse()) {
            Ok(bits) => tiles.push(LayerTileData::from_bits(bits, tilesets)),
            Err(e) => {
                return Err(Error::CsvDecodingError(
                    CsvDecodingError::TileDataParseError(e),
                ));
            }
        }
    }
    Ok(tiles)
}

fn convert_to_tiles(data: &[u8], tilesets: &[MapTilesetGid]) -> Result<Vec<Option<LayerTileData>>> {
    let (chunks, remainder) = data.as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(Error::InvalidTileFound);
    }
    Ok(chunks
        .iter()
        .map(|chunk| LayerTileData::from_bits(u32::from_le_bytes(*chunk), tilesets))
        .collect())
}
