//! A picture in no format zgx decodes fails with `image`'s own words, as it
//! did when `image` chose the decoder (zgx-decode chooses it now, so that
//! `image`'s JPEG decoder isn't linked beside zgx's).
use std::sync::Arc;

/// A BMP's header, which `image` recognises and zgx doesn't decode.
const BMP: &[u8] = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\x01\0\x18\0";

fn said(result: Result<Arc<zgx::image::ImageData>, zgx_decode::DecodeError>) -> String {
    match result {
        Ok(_) => "decoded".into(),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_format_left_out_is_named_as_unsupported() {
    assert_eq!(
        said(zgx_decode::decode_image(BMP)),
        "The image format Bmp is not supported"
    );
    assert_eq!(
        said(zgx_decode::decode_image_kept(BMP.into())),
        "The image format Bmp is not supported"
    );
}

#[test]
fn bytes_of_no_format_are_said_to_be_unknown() {
    let bytes = b"not a picture at all";
    assert_eq!(
        said(zgx_decode::decode_image(bytes)),
        "The image format could not be determined"
    );
    assert_eq!(
        said(zgx_decode::decode_image_kept(bytes[..].into())),
        "The image format could not be determined"
    );
}
