use std::str::FromStr;

use crate::{CompressionLevel, EncodeHookConfig, EncodingFormat};
#[cfg(feature = "brotli")]
use async_compression::tokio::bufread::BrotliEncoder;
#[cfg(feature = "deflate")]
use async_compression::tokio::bufread::DeflateEncoder;
#[cfg(feature = "gzip")]
use async_compression::tokio::bufread::GzipEncoder;
#[cfg(feature = "zstd")]
use async_compression::tokio::bufread::ZstdEncoder;
use cel::Context;
use futures_util::TryStreamExt as _;
use http::{
    HeaderValue,
    header::{ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING},
};
use http_body::Frame;
use http_body_util::{BodyDataStream, BodyExt as _};
use hyper_body_utils::HttpBody;
use tokio_util::{bytes::Bytes, io::StreamReader};
use vetis::{
    Request, Response, VetisFutureResult,
    errors::VetisError,
    hook::{Hook, HookConfig as _, HookPhase},
    matcher::Matcher,
};
use vetis_tokio::io::ReaderStream;

/// Encode path
pub struct EncodeHook {
    matcher: Option<Box<dyn Matcher>>,
    config: EncodeHookConfig,
}

unsafe impl Send for EncodeHook {}
unsafe impl Sync for EncodeHook {}

impl EncodeHook {
    /// Create a new encode hook with provided configuration
    ///
    /// # Arguments
    ///
    /// * `config` - The encode hook configuration
    ///
    /// # Returns
    ///
    /// * `EncodeHook` - The encode hook
    pub fn new(config: EncodeHookConfig) -> EncodeHook {
        EncodeHook { matcher: None, config }
    }

    /// Return reference to the hook configuration
    pub fn config(&self) -> &EncodeHookConfig {
        &self.config
    }

    /// Return mutable reference to the hook configuration
    pub fn config_mut(&mut self) -> &mut EncodeHookConfig {
        &mut self.config
    }
}

impl Hook for EncodeHook {
    fn init<'a>(&'a mut self) -> VetisFutureResult<'a, ()> {
        Box::pin(async move {
            let matcher = self
                .config
                .matcher()
                .map(|matcher_config| matcher_config.boxed_matcher());
            self.matcher = matcher;
            Ok(())
        })
    }

    fn has_matches(&self, context: &Context) -> bool {
        if let Some(matcher) = &self.matcher { matcher.is_match(context) } else { true }
    }

    fn phase(&self) -> HookPhase {
        HookPhase::PostContent
    }

    fn matcher_mut(&mut self) -> Option<&mut Box<dyn Matcher>> {
        self.matcher
            .as_mut()
    }

    fn handle<'a>(
        &'a self,
        request: Request,
        response: Option<Response>,
    ) -> VetisFutureResult<'a, (Request, Option<Response>)> {
        let future = async move {
            if let Some(actual_response) = &response {
                if let Some(content_length) = actual_response
                    .as_ref()
                    .headers
                    .get(http::header::CONTENT_LENGTH)
                {
                    if let Ok(content_length) = content_length.to_str() {
                        if let Ok(content_length) = content_length.parse::<usize>() {
                            if content_length
                                < self
                                    .config
                                    .minimum_size()
                            {
                                return Ok((request, response));
                            }
                        }
                    }
                }
            }

            let content_encoding = request
                .headers()
                .get(CONTENT_ENCODING)
                .map(|v| {
                    v.to_str()
                        .unwrap_or_default()
                });

            let cache_control = request
                .headers()
                .get(CACHE_CONTROL)
                .map(|v| {
                    v.to_str()
                        .unwrap_or_default()
                });

            if let Some(_) = content_encoding
                && let Some(cache_control) = cache_control
                && cache_control.contains("no-transform")
            {
                return Ok((request, response));
            }

            if !request
                .headers()
                .contains_key(ACCEPT_ENCODING)
            {
                return Ok((request, response));
            }

            let accept_encoding = request
                .headers()
                .get(ACCEPT_ENCODING)
                .map(|v| {
                    v.to_str()
                        .unwrap_or_default()
                });

            let accept_encoding = accept_encoding
                .map(|v| v.to_lowercase())
                .unwrap();

            if accept_encoding.contains("identity") {
                return Ok((request, response));
            }

            let Ok(accept_encoding) = EncodingFormat::from_str(&accept_encoding) else {
                return Err(VetisError::hook("Invalid encoding!"));
            };

            let encoding_with_level = self
                .config
                .formats()
                .iter()
                .find(|format| *format.format() == accept_encoding);
            if let Some(encoding_with_level) = encoding_with_level
                && let Some(response) = response
            {
                let encoding = encoding_with_level.format();
                let level = encoding_with_level
                    .level()
                    .unwrap_or(&crate::CompressionLevel::Default);

                let inner_response = response.into_inner();
                let (parts, body) = inner_response.into_parts();

                let data_stream = body.into_data_stream();
                let stream_reader = StreamReader::new(data_stream);

                let response_builder = Response::builder()
                    .headers(parts.headers)
                    .header(
                        CONTENT_ENCODING,
                        HeaderValue::from_str(&encoding.to_string()).expect("Invalid header value"),
                    )
                    .version(parts.version)
                    .status(parts.status);

                let new_response = match encoding {
                    #[cfg(feature = "gzip")]
                    EncodingFormat::Gzip => {
                        let reader_stream = encode_gzip(stream_reader, level);
                        Ok::<Response, VetisError>(
                            response_builder
                                .body(HttpBody::stream(reader_stream.map_ok(Frame::data))),
                        )
                    }
                    #[cfg(feature = "deflate")]
                    EncodingFormat::Deflate => {
                        let reader_stream = encode_deflate(stream_reader, level);
                        Ok(response_builder
                            .body(HttpBody::stream(reader_stream.map_ok(Frame::data))))
                    }
                    #[cfg(feature = "brotli")]
                    EncodingFormat::Brotli => {
                        let reader_stream = encode_brotli(stream_reader, level);
                        Ok(response_builder
                            .body(HttpBody::stream(reader_stream.map_ok(Frame::data))))
                    }
                    #[cfg(feature = "zstd")]
                    EncodingFormat::Zstd => {
                        let reader_stream = encode_zstd(stream_reader, level);
                        Ok(response_builder
                            .body(HttpBody::stream(reader_stream.map_ok(Frame::data))))
                    }
                }?;

                Ok((request, Some(new_response)))
            } else {
                Ok((request, response))
            }
        };
        Box::pin(future)
    }
}

#[cfg(feature = "gzip")]
fn encode_gzip(
    stream_reader: StreamReader<BodyDataStream<HttpBody>, Bytes>,
    level: &CompressionLevel,
) -> ReaderStream<GzipEncoder<StreamReader<BodyDataStream<HttpBody>, Bytes>>> {
    let encoder = match level {
        CompressionLevel::Default => GzipEncoder::new(stream_reader),
        CompressionLevel::Fastest => {
            GzipEncoder::with_quality(stream_reader, async_compression::Level::Fastest)
        }
        CompressionLevel::Best => {
            GzipEncoder::with_quality(stream_reader, async_compression::Level::Best)
        }
    };
    ReaderStream::new(encoder)
}

#[cfg(feature = "deflate")]
fn encode_deflate(
    stream_reader: StreamReader<BodyDataStream<HttpBody>, Bytes>,
    level: &CompressionLevel,
) -> ReaderStream<DeflateEncoder<StreamReader<BodyDataStream<HttpBody>, Bytes>>> {
    let encoder = match level {
        CompressionLevel::Default => DeflateEncoder::new(stream_reader),
        CompressionLevel::Fastest => {
            DeflateEncoder::with_quality(stream_reader, async_compression::Level::Fastest)
        }
        CompressionLevel::Best => {
            DeflateEncoder::with_quality(stream_reader, async_compression::Level::Best)
        }
    };
    ReaderStream::new(encoder)
}

#[cfg(feature = "brotli")]
fn encode_brotli(
    stream_reader: StreamReader<BodyDataStream<HttpBody>, Bytes>,
    level: &CompressionLevel,
) -> ReaderStream<BrotliEncoder<StreamReader<BodyDataStream<HttpBody>, Bytes>>> {
    let encoder = match level {
        CompressionLevel::Default => BrotliEncoder::new(stream_reader),
        CompressionLevel::Fastest => {
            BrotliEncoder::with_quality(stream_reader, async_compression::Level::Fastest)
        }
        CompressionLevel::Best => {
            BrotliEncoder::with_quality(stream_reader, async_compression::Level::Best)
        }
    };
    ReaderStream::new(encoder)
}

#[cfg(feature = "zstd")]
fn encode_zstd(
    stream_reader: StreamReader<BodyDataStream<HttpBody>, Bytes>,
    level: &CompressionLevel,
) -> ReaderStream<ZstdEncoder<StreamReader<BodyDataStream<HttpBody>, Bytes>>> {
    let encoder = match level {
        CompressionLevel::Default => ZstdEncoder::new(stream_reader),
        CompressionLevel::Fastest => {
            ZstdEncoder::with_quality(stream_reader, async_compression::Level::Fastest)
        }
        CompressionLevel::Best => {
            ZstdEncoder::with_quality(stream_reader, async_compression::Level::Best)
        }
    };
    ReaderStream::new(encoder)
}
