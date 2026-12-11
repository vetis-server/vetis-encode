#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

#[cfg(not(any(
    feature = "brotli",
    feature = "gzip",
    feature = "deflate",
    feature = "zstd"
)))]
compile_error!(
    "You must enable at least one of the following compression methods: brotli, gzip, deflate or zstd"
);

#[cfg(feature = "runtime-tokio")]
use crate::tokio::EncodeHook;
use serde::{Deserialize, Serialize};
use std::{fmt::Display, str::FromStr};
use thiserror::Error;
use vetis::{
    VetisHook, VetisResult,
    errors::{ConfigError, VetisError},
    matcher::MatcherConfig,
};

#[cfg(feature = "runtime-tokio")]
/// Tokio runtime support module
pub mod tokio;

#[cfg(test)]
mod tests;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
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

impl FromStr for EncodingFormat {
    type Err = EncodingError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "gzip" => Ok(EncodingFormat::Gzip),
            "br" => Ok(EncodingFormat::Brotli),
            "deflate" => Ok(EncodingFormat::Deflate),
            "zstd" => Ok(EncodingFormat::Zstd),
            _ => Err(EncodingError::new("Invalid encoding!")),
        }
    }
}

#[derive(Error, Debug, PartialEq, Eq, PartialOrd, Ord)]
/// Encoding error
pub struct EncodingError(String);

impl EncodingError {
    /// Construct an error from a message
    pub fn new(message: &str) -> Self {
        Self(message.to_string())
    }
}

impl Display for EncodingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Encoding format error: {}", self.0)
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
/// Compression level for the encoding format.
pub enum CompressionLevel {
    /// Default compression level.
    Default,
    /// Fastest compression level.
    Fastest,
    /// Best compression level.
    Best,
}

impl FromStr for CompressionLevel {
    type Err = CompressionLevelError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "default" | "DEFAULT" => Ok(CompressionLevel::Default),
            "fastest" | "FASTEST" => Ok(CompressionLevel::Fastest),
            "best" | "BEST" => Ok(CompressionLevel::Best),
            &_ => Err(CompressionLevelError(s.into())),
        }
    }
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

/// InvalidAlpnError type is a custom error for invalid alpn code
#[derive(Error, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompressionLevelError(String);

impl Display for CompressionLevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Compression level error: {}", self.0)
    }
}

/// Configuration for an encoding format.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FormatConfig {
    format: EncodingFormat,
    level: Option<CompressionLevel>,
}

impl Display for FormatConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "format: {}, level: {:?}", self.format, self.level)
    }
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
        S: Into<EncodingFormat>,
    {
        FormatConfig {
            format: format.into(),
            level,
        }
    }

    /// Returns the encoding format.
    ///
    /// # Returns
    ///
    /// * `&Str` - The encoding format.
    pub fn format(&self) -> &EncodingFormat {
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
        S: Into<EncodingFormat>,
    {
        self.formats.push(FormatConfig {
            format: format.into(),
            level,
        });
        self
    }

    /// Build the `ProxyHookConfig` with the configured settings.
    ///
    /// # Returns
    ///
    /// * `VetisResult<ProxyHookConfig>` - The `ProxyHookConfig` with the configured settings.
    pub fn build(self) -> VetisResult<EncodeHookConfig> {
        if self.minimum_size == 0 {
            return Err(VetisError::config(ConfigError::hook(
                "minimum_size must be greater than 0",
            )));
        }

        if self.formats.is_empty() {
            return Err(VetisError::config(ConfigError::hook(
                "You must specifiy at least one encoding format!",
            )));
        }

        Ok(EncodeHookConfig {
            matcher: self.matcher,
            formats: self.formats,
            minimum_size: self.minimum_size,
        })
    }
}

/// Configuration for a proxy path.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct EncodeHookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    formats: Vec<FormatConfig>,
    minimum_size: usize,
}

#[typetag::serde(name = "encode")]
impl vetis::hook::HookConfig for EncodeHookConfig {
    fn matcher(&self) -> Option<&dyn MatcherConfig> {
        self.matcher.as_ref().map(|m| m.as_ref())
    }

    fn boxed_clone(&self) -> Box<dyn vetis::hook::HookConfig> {
        Box::new(self.clone())
    }

    fn boxed_hook(&self) -> Box<dyn VetisHook> {
        Box::new(EncodeHook::new(self.clone()))
    }
}

impl EncodeHookConfig {
    /// Creates a new `HookConfigBuilder` with default settings.
    ///
    /// # Returns
    ///
    /// * `HookConfigBuilder` - The builder.
    pub fn builder() -> HookConfigBuilder {
        HookConfigBuilder {
            matcher: None,
            formats: Vec::new(),
            minimum_size: 0,
        }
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
