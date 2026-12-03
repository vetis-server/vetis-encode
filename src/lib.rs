#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
use std::fmt::Display;

#[cfg(feature = "runtime-tokio")]
use crate::tokio::EncodeHook;
use compact_str::ToCompactString;
use serde::{Deserialize, Serialize};
use vetis::{
    Str, VetisHook, VetisResult,
    errors::{ConfigError, VetisError},
    matcher::MatcherConfig,
};

#[cfg(feature = "runtime-tokio")]
/// Tokio runtime support module
pub mod tokio;

#[cfg(test)]
mod tests;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// Encoding formats supported by the encode hook.
pub enum EncodingFormat {
    /// Gzip encoding format.
    Gzip,
    /// Brotli encoding format.
    Brotli,
    /// Deflate encoding format.
    Deflate,
    /// Zstd encoding format.
    Zstd,
}

impl Display for EncodingFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncodingFormat::Gzip => write!(f, "gzip"),
            EncodingFormat::Brotli => write!(f, "br"),
            EncodingFormat::Deflate => write!(f, "deflate"),
            EncodingFormat::Zstd => write!(f, "zstd"),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// Compression level for the encoding format.
pub enum CompressionLevel {
    /// Default compression level.
    Default,
    /// Fastest compression level.
    Fastest,
    /// Best compression level.
    Best,
}

impl Display for CompressionLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompressionLevel::Default => write!(f, "default"),
            CompressionLevel::Fastest => write!(f, "fastest"),
            CompressionLevel::Best => write!(f, "best"),
        }
    }
}

/// Configuration for an encoding format.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FormatConfig {
    format: Str,
    level: Option<CompressionLevel>,
}

impl FormatConfig {
    /// Creates a new `FormatConfig` with the specified format and compression level.
    ///
    /// # Arguments
    ///
    /// * `format` - The encoding format (e.g., "gzip", "brotli").
    /// * `level` - The compression level for the encoding format.
    ///
    /// # Returns
    ///
    /// * `Self` - The new `FormatConfig`.
    pub fn new<S>(format: S, level: Option<CompressionLevel>) -> Self
    where
        S: AsRef<str>,
    {
        FormatConfig {
            format: format
                .as_ref()
                .to_compact_string(),
            level,
        }
    }

    /// Returns the encoding format.
    ///
    /// # Returns
    ///
    /// * `&Str` - The encoding format.
    pub fn format(&self) -> &Str {
        &self.format
    }

    /// Returns the compression level for the encoding format.
    ///
    /// # Returns
    ///
    /// * `Option<&CompressionLevel>` - The compression level for the encoding format.
    pub fn level(&self) -> Option<&CompressionLevel> {
        self.level.as_ref()
    }
}

/// Builder for creating `HookConfigBuilder` instances.
pub struct HookConfigBuilder {
    matcher: Option<Box<dyn MatcherConfig>>,
    formats: Vec<FormatConfig>,
    minimum_size: usize,
}

impl HookConfigBuilder {
    /// Allow set a matcher
    ///
    /// # Arguments
    ///
    /// * `matcher` - A matcher configuration to be used in the hook.
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn matcher<M>(mut self, matcher: M) -> Self
    where
        M: MatcherConfig + 'static,
    {
        self.matcher = Some(Box::new(matcher));
        self
    }

    /// Allow set the target of the encode hook.
    ///
    /// # Arguments
    ///
    /// * `minimum_size` - The minimum size of the request body to be encoded.
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn minimum_size(mut self, minimum_size: usize) -> Self {
        self.minimum_size = minimum_size;
        self
    }

    /// Allow set the formats of the encode hook.
    ///
    /// # Arguments
    ///
    /// * `formats` - The formats of the request body to be encoded.
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn add_format<S>(mut self, format: S, level: Option<CompressionLevel>) -> Self
    where
        S: AsRef<str>,
    {
        self.formats
            .push(FormatConfig {
                format: format
                    .as_ref()
                    .to_compact_string(),
                level,
            });
        self
    }

    /// Build the `ProxyHookConfig` with the configured settings.
    ///
    /// # Returns
    ///
    /// * `VetisResult<ProxyHookConfig>` - The `ProxyHookConfig` with the configured settings.
    pub fn build(self) -> VetisResult<HookConfig> {
        if self.minimum_size == 0 {
            return Err(VetisError::config(ConfigError::hook(
                "minimum_size must be greater than 0",
            )));
        }

        Ok(HookConfig {
            matcher: self.matcher,
            formats: self.formats,
            minimum_size: self.minimum_size,
        })
    }
}

/// Configuration for a proxy path.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct HookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    formats: Vec<FormatConfig>,
    minimum_size: usize,
}

#[typetag::serde(name = "encode")]
impl vetis::hook::HookConfig for HookConfig {
    fn matcher(&self) -> Option<&dyn MatcherConfig> {
        self.matcher
            .as_ref()
            .map(|m| m.as_ref())
    }

    fn boxed_clone(&self) -> Box<dyn vetis::hook::HookConfig> {
        Box::new(self.clone())
    }

    fn boxed_hook(&self) -> Box<dyn VetisHook> {
        Box::new(EncodeHook::new(self.clone()))
    }
}

impl HookConfig {
    /// Creates a new `HookConfigBuilder` with default settings.
    ///
    /// # Returns
    ///
    /// * `HookConfigBuilder` - The builder.
    pub fn builder() -> HookConfigBuilder {
        HookConfigBuilder { matcher: None, formats: Vec::new(), minimum_size: 0 }
    }

    /// Returns formats of encode hook.
    ///
    /// # Returns
    ///
    /// * `&Vec<FormatConfig>` - The formats of encode hook.
    pub fn formats(&self) -> &Vec<FormatConfig> {
        &self.formats
    }

    /// Returns mutable reference to the formats of encode hook.
    ///
    /// # Returns
    ///
    /// * `&mut Vec<FormatConfig>` - The formats of encode hook.
    pub fn formats_mut(&mut self) -> &mut Vec<FormatConfig> {
        &mut self.formats
    }

    /// Returns minimum size of encode hook.
    ///
    /// # Returns
    ///
    /// * `&usize` - The minimum size of encode hook.
    pub fn minimum_size(&self) -> usize {
        self.minimum_size
    }

    /// Returns mutable reference to the minimum size of encode hook.
    ///
    /// # Returns
    ///
    /// * `&mut usize` - The minimum size of encode hook.
    pub fn minimum_size_mut(&mut self) -> &mut usize {
        &mut self.minimum_size
    }
}
