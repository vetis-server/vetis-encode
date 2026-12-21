#[cfg(feature = "runtime-tokio")]
mod tokio {
    use crate::common::CA_CERT;
    use caramelo::{expect, matchers::eq};
    use deboa::{
        cert::{CertificateExt as _, ContentEncoding},
        request,
    };
    use deboa_tokio::cert::DeboaCertificate;
    use http::{HeaderValue, Version, header::CONTENT_ENCODING};
    use serde::Deserialize;
    use std::path::Path;
    use tokio::fs::read_to_string;
    use vetis::{VetisServer, VetisTestResult};
    #[allow(unused_imports)]
    use vetis_encode::EncodeHookConfig;
    #[allow(unused_imports)]
    use vetis_flash::FlashHookConfig;
    #[allow(unused_imports)]
    use vetis_log::appender::StderrLogConfig;
    use vetis_tokio::{ServerConfig, Vetis};

    #[allow(unused)]
    #[derive(Deserialize, Clone, Debug)]
    pub struct VetisConfig {
        worker_threads: usize,
        max_blocking_threads: usize,
        server: ServerConfig,
    }

    #[tokio::test]
    async fn test_from_file() -> VetisTestResult<()> {
        let config_path = Path::new("files/public/vetis-encoding.yaml");
        if config_path.exists() {
            let file = read_to_string(&config_path).await.unwrap();
            let config = serde_yaml_ng::from_str::<VetisConfig>(&file).unwrap();

            let config_clone = config.server.clone();
            expect(config_clone.hosts().len()).to_be(eq(1));

            let host = &config_clone.hosts()[0];
            expect(host.hostname()).to_be(eq("localhost"));

            let mut server = Vetis::from_config(config.server);
            server.start().await?;

            let cert = tokio::fs::read(CA_CERT).await?;
            let client = deboa_tokio::Client::builder()
                .certificate(DeboaCertificate::from_slice(&cert, ContentEncoding::DER))
                .brotli()
                .build();

            let response = request::get("https://localhost:8443/template")?
                .version(Version::HTTP_2)
                .send_with(&client)
                .await?;

            assert_eq!(response.status(), http::StatusCode::OK);
            assert_eq!(
                response.headers().get(CONTENT_ENCODING),
                Some(HeaderValue::from_str("br")?).as_ref()
            );

            #[cfg(target_family = "unix")]
            assert_eq!(
                response.text().await?,
                "<html>\n\n<head>\n    <title>\n         Vetis! \n    </title>\n</head>\n\n<body>\n\n</body>\n\n</html>\n"
            );
            #[cfg(target_os = "windows")]
            assert_eq!(
                response.text().await?,
                "<html>\r\n\r\n<head>\r\n    <title>\r\n         Vetis! \r\n    </title>\r\n</head>\r\n\r\n<body>\r\n\r\n</body>\r\n\r\n</html>\r\n"
            );

            server.stop().await?;
        } else {
            eprintln!(
                "Failed to start server: Config file does not exist: {}",
                config_path.display()
            );
        }

        Ok(())
    }
}
