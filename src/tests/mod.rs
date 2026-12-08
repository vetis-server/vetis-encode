use crate::{CompressionLevel, EncodeHookConfig, EncodingFormat, FormatConfig};
use caramelo::{
    and, expect,
    matchers::{eq, gt, item, truthy},
};
use deboa::TestResult;

#[test]
fn test_format_config() -> TestResult<()> {
    let format_config = FormatConfig::new(EncodingFormat::Gzip, Some(CompressionLevel::Fastest));
    expect(format_config.format()).to_be(eq(&EncodingFormat::Gzip));
    expect(format_config.level()).to_be(eq(Some(&CompressionLevel::Fastest)));
    Ok(())
}

#[test]
fn test_hook_config_builder() -> TestResult<()> {
    let format_config = FormatConfig::new(EncodingFormat::Gzip, Some(CompressionLevel::Default));
    let hook_config = EncodeHookConfig::builder()
        .add_format(EncodingFormat::Gzip, Some(CompressionLevel::Default))
        .minimum_size(512)
        .build()?;
    expect(
        hook_config
            .formats()
            .clone(),
    )
    .to_have(item(format_config));
    expect(hook_config.minimum_size()).to_be(and!(gt(0), eq(512)));
    Ok(())
}

#[test]
fn test_hook_mutate_size_config() -> TestResult<()> {
    let mut hook_config = EncodeHookConfig::builder()
        .add_format(EncodingFormat::Gzip, Some(CompressionLevel::Default))
        .minimum_size(512)
        .build()?;
    *hook_config.minimum_size_mut() = 1024;
    expect(hook_config.minimum_size()).to_be(and!(gt(0), eq(1024)));
    Ok(())
}

#[test]
fn test_hook_mutate_formats_config() -> TestResult<()> {
    let mut hook_config = EncodeHookConfig::builder()
        .add_format(EncodingFormat::Gzip, Some(CompressionLevel::Default))
        .minimum_size(512)
        .build()?;
    hook_config
        .formats_mut()
        .clear();
    expect(
        hook_config
            .formats()
            .len(),
    )
    .to_be(eq(0));
    Ok(())
}

#[test]
fn test_minimum_size_config_fail() -> TestResult<()> {
    let config = EncodeHookConfig::builder()
        .add_format(EncodingFormat::Gzip, Some(CompressionLevel::Default))
        .minimum_size(0)
        .build();
    expect(config.is_err()).to_be(truthy());
    expect(
        config
            .err()
            .unwrap()
            .to_string(),
    )
    .to_be(eq("Configuration error: Invalid hook config: minimum_size must be greater than 0"));
    Ok(())
}

#[test]
fn test_missing_format_config_fail() -> TestResult<()> {
    let config = EncodeHookConfig::builder()
        .minimum_size(512)
        .build();
    expect(config.is_err()).to_be(truthy());
    expect(
        config
            .err()
            .unwrap()
            .to_string(),
    )
    .to_be(eq(
        "Configuration error: Invalid hook config: You must specifiy at least one encoding format!",
    ));
    Ok(())
}

#[test]
fn test_display_compression_level() -> TestResult<()> {
    expect(CompressionLevel::Best.to_string()).to_be(eq("best"));
    expect(CompressionLevel::Fastest.to_string()).to_be(eq("fastest"));
    expect(CompressionLevel::Default.to_string()).to_be(eq("default"));
    Ok(())
}

#[test]
fn test_display_encoding_format() -> TestResult<()> {
    expect(EncodingFormat::Brotli.to_string()).to_be(eq("br"));
    expect(EncodingFormat::Gzip.to_string()).to_be(eq("gzip"));
    expect(EncodingFormat::Zstd.to_string()).to_be(eq("zstd"));
    expect(EncodingFormat::Deflate.to_string()).to_be(eq("deflate"));
    Ok(())
}
