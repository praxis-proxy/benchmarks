//! Built-in proxy configuration for Envoy.

use std::path::PathBuf;

use super::ProxyConfig;

// -----------------------------------------------------------------------------
// EnvoyConfig
// -----------------------------------------------------------------------------

/// Built-in [`ProxyConfig`] for Envoy via Docker.
///
/// Starts an Envoy container with resource limits matching the comparison benchmark constraints.
///
/// ```rust
/// use praxis_proxy_benchmarks::proxy::{EnvoyConfig, ProxyConfig};
///
/// let mut config = EnvoyConfig::default();
/// let (_, args) = config.start_command();
/// assert_eq!(
///     args.last().map(String::as_str),
///     Some("envoyproxy/envoy:v1.40.2")
/// );
///
/// config.image = Some("registry.example/envoy:custom".to_owned());
/// let (_, args) = config.start_command();
/// assert_eq!(
///     args.last().map(String::as_str),
///     Some("registry.example/envoy:custom")
/// );
/// ```
#[derive(Debug)]
pub struct EnvoyConfig {
    /// Listen address on the host (e.g. "127.0.0.1:8080").
    pub address: String,

    /// Path to the Envoy YAML config file.
    pub config: PathBuf,

    /// Docker container name.
    pub container_name: String,

    /// Optional Docker image override.
    pub image: Option<String>,
}

impl Default for EnvoyConfig {
    fn default() -> Self {
        Self {
            address: "127.0.0.1:18091".into(),
            config: super::config_dir().join("envoy.yaml"),
            container_name: "praxis-bench-envoy".into(),
            image: None,
        }
    }
}

impl ProxyConfig for EnvoyConfig {
    fn name(&self) -> &str {
        "envoy"
    }

    fn listen_address(&self) -> &str {
        &self.address
    }

    fn start_command(&self) -> (String, Vec<String>) {
        let config_abs = std::fs::canonicalize(&self.config).unwrap_or_else(|_| self.config.clone());

        (
            "docker".into(),
            vec![
                "run".into(),
                "--rm".into(),
                "--name".into(),
                self.container_name.clone(),
                "--network".into(),
                "host".into(),
                "--cpus=4.0".into(),
                "--memory=2g".into(),
                "-v".into(),
                format!("{}:/etc/envoy/envoy.yaml:ro", config_abs.display()),
                self.image.as_deref().unwrap_or("envoyproxy/envoy:v1.40.2").to_owned(),
            ],
        )
    }

    fn config_path(&self) -> &std::path::Path {
        &self.config
    }

    fn container_name(&self) -> Option<&str> {
        Some(&self.container_name)
    }
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
#[expect(clippy::allow_attributes, reason = "blanket test suppressions")]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn envoy_config_defaults() {
        let config = EnvoyConfig::default();

        assert_eq!(config.name(), "envoy");
        assert_eq!(config.listen_address(), "127.0.0.1:18091");
        assert_eq!(config.container_name(), Some("praxis-bench-envoy"));
        assert_eq!(config.health_url(), None, "envoy has no built-in health URL");
    }

    #[test]
    fn envoy_start_command_runs_docker_with_defaults() {
        let config = EnvoyConfig::default();
        let (cmd, args) = config.start_command();

        assert_eq!(cmd, "docker", "envoy runs via docker");
        assert!(args.contains(&"run".to_owned()), "must be a docker run");
        assert!(args.contains(&"--name".to_owned()), "must name the container");
        assert!(
            args.contains(&"praxis-bench-envoy".to_owned()),
            "must pass the container name"
        );
        assert!(args.contains(&"--cpus=4.0".to_owned()), "must apply the CPU limit");
        assert_eq!(
            args.last().map(String::as_str),
            Some("envoyproxy/envoy:v1.40.2"),
            "must fall back to the default envoy image"
        );
    }

    #[test]
    fn envoy_start_command_uses_image_override() {
        let config = EnvoyConfig {
            image: Some("myregistry/envoy:test".into()),
            ..Default::default()
        };
        let (_cmd, args) = config.start_command();
        assert!(
            args.contains(&"myregistry/envoy:test".to_owned()),
            "an image override must appear in the command"
        );
    }
}
