//! The CLI, library and Compose environment must benchmark the same Envoy build.

#[cfg(test)]
mod tests {
    use std::{error::Error, process::Command};

    use praxis_proxy_benchmarks::proxy::{EnvoyConfig, ProxyConfig as _};
    use serde_yaml::Value;

    #[test]
    fn envoy_image_matches_across_cli_library_and_compose() -> Result<(), Box<dyn Error>> {
        let compose: Value = serde_yaml::from_str(include_str!("../comparison/docker-compose.yml"))?;
        let image = compose
            .get("services")
            .and_then(|services| services.get("envoy"))
            .and_then(|service| service.get("image"))
            .and_then(Value::as_str)
            .ok_or("missing Envoy image in Compose")?;

        let (_, args) = EnvoyConfig::default().start_command();

        assert_eq!(
            args.last().map(String::as_str),
            Some(image),
            "library and Compose must agree"
        );

        let help = Command::new(env!("CARGO_BIN_EXE_praxis-bench"))
            .arg("--help")
            .output()?;

        assert!(help.status.success(), "the CLI must print help successfully");
        assert!(
            String::from_utf8(help.stdout)?.contains(&format!("[default: {image}]")),
            "the CLI must advertise the Compose image"
        );
        Ok(())
    }
}
