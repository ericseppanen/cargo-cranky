use std::env::current_dir;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::Options;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CrankyConfig {
    #[serde(default)]
    inherit: bool,
    inherit_path: Option<PathBuf>,
    #[serde(default)]
    lints: Vec<LintConfig>,
    #[serde(default, flatten)]
    inline_lints: Option<LintConfig>,
}

impl CrankyConfig {
    /// Try to read a config file.
    ///
    /// If the file is not found, returns `Ok(None)`. This makes
    /// it easier to scan up the directory hierarchy.
    fn try_from_file(path: &Path, options: &Options) -> Result<Option<Self>> {
        match fs::read(path) {
            Ok(toml_bytes) => {
                if options.verbose > 0 {
                    eprintln!("Read config file at {:?}", path);
                }
                let config: CrankyConfig = toml::from_slice(&toml_bytes)?;
                Ok(Some(config))
            }
            Err(e) => {
                match e.kind() {
                    // For convenience we handle NotFound differently.
                    io::ErrorKind::NotFound => {
                        if options.verbose > 0 {
                            eprintln!("No config file at {:?}", path);
                        }
                        Ok(None)
                    }
                    // Any other error gets passed through.
                    _ => Err(e).with_context(|| format!("Failed to read file {:?}", path)),
                }
            }
        }
    }

    /// Flatten this config into a list of lints.
    fn flatten(self) -> Vec<(LintVariant, String)> {
        // Take the inline lints first, followed by the list of lint configs.
        let configs = self.inline_lints.into_iter().chain(self.lints);

        configs
            .into_iter()
            .flat_map(LintConfig::into_lints)
            .collect()
    }
}

#[derive(Debug, Default, PartialEq, Deserialize)]
pub(crate) struct LintConfig {
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default)]
    warn: Vec<String>,
    #[serde(default)]
    deny: Vec<String>,
    #[serde(default)]
    forbid: Vec<String>,
}

impl LintConfig {
    fn into_lints(self) -> Vec<(LintVariant, String)> {
        self.forbid
            .into_iter()
            .map(|lint| (LintVariant::Forbid, lint))
            .chain(self.deny.into_iter().map(|lint| (LintVariant::Deny, lint)))
            .chain(self.warn.into_iter().map(|lint| (LintVariant::Warn, lint)))
            .chain(
                self.allow
                    .into_iter()
                    .map(|lint| (LintVariant::Allow, lint)),
            )
            .collect()
    }
}

pub(crate) fn make_lint_arguments(
    lints: impl IntoIterator<Item = (LintVariant, String)>,
) -> impl Iterator<Item = String> {
    lints
        .into_iter()
        .map(|(variant, name)| format!("{}{name}", variant.to_arg()))
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LintVariant {
    Allow,
    Warn,
    Deny,
    Forbid,
}

impl LintVariant {
    pub(crate) fn to_arg(self) -> &'static str {
        match self {
            LintVariant::Allow => "-A",
            LintVariant::Warn => "-W",
            LintVariant::Deny => "-D",
            LintVariant::Forbid => "-F",
        }
    }
}

enum ConfigPath {
    Directory(PathBuf),
    File(PathBuf),
}

impl ConfigPath {
    // Ensure that this path either refers to a file or has had the default `Cranky.toml` filename appended.
    fn ensure_file(&self) -> PathBuf {
        match self {
            ConfigPath::Directory(dir) => dir.join("Cranky.toml"),
            ConfigPath::File(file) => file.clone(),
        }
    }

    // Go up one level in the directory hierarchy.
    fn parent(&self) -> Option<&Path> {
        match self {
            ConfigPath::Directory(dir) => dir.parent(),
            ConfigPath::File(_) => {
                // We shouldn't need this code path; once we specify a parent
                // by path no additional hierachical search will be done.
                None
            }
        }
    }
}

/// Read the cranky configuration files, and generate a list of lints in order.
pub(crate) fn get_config(options: &Options) -> Result<Vec<(LintVariant, String)>> {
    let mut configs = Vec::new();

    let mut hierarchical_search = true;

    // Search for Cranky.toml in all parent directories, or following the inherit_path directive.
    let start_path = current_dir()
        .expect("current dir")
        .canonicalize()
        .expect("canonicalize current dir");
    let mut config_path = ConfigPath::Directory(start_path);

    loop {
        let config_file_path = config_path.ensure_file();
        let config_maybe = CrankyConfig::try_from_file(&config_file_path, options)?;

        // If this path was specified via `inherit_path`, print a warning if it's not found.
        if config_maybe.is_none() && !hierarchical_search {
            bail!("failed to read config {}", config_file_path.display());
        }

        if let Some(config) = config_maybe {
            let inherit = config.inherit;
            let inherit_path = config.inherit_path.clone();
            configs.push(config);
            if let Some(inherit_path) = inherit_path {
                if options.verbose > 0 {
                    eprintln!("Inherit config from path {}", inherit_path.display());
                }
                config_path = ConfigPath::File(inherit_path);
                hierarchical_search = false;
                continue;
            }
            // If inherit=true, keep searching for parent configs. Otherwise, stop now.
            if inherit {
                if options.verbose > 0 {
                    eprintln!("searching for parent config");
                }
            } else {
                break;
            }
        }

        if hierarchical_search {
            match config_path.parent() {
                Some(parent) => {
                    config_path = ConfigPath::Directory(parent.to_owned());
                }
                None => {
                    break;
                }
            }
        }
    }

    // Iterate over configs in reverse order: parents first, then children.
    let lints: Vec<(LintVariant, String)> = configs
        .into_iter()
        .rev()
        .flat_map(CrankyConfig::flatten)
        .collect();

    if lints.is_empty() && options.verbose > 0 {
        eprintln!("No Cranky lints found.");
    }

    Ok(lints)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn parse_toml_1() {
        let toml_bytes = br#"
            warn = [
                "aaa",
                "bbb",
            ]"#;
        let config: LintConfig = toml::from_slice(toml_bytes).unwrap();

        assert_eq!(
            config,
            LintConfig {
                allow: vec![],
                warn: vec!["aaa".into(), "bbb".into()],
                deny: vec![],
                forbid: vec![],
            }
        )
    }

    #[test]
    fn parse_toml_2() {
        let toml_bytes = br#"
            allow = [ "aaa" ]
            warn = [ "bbb" ]
            deny = [ "ccc" ]
            forbid = [ "ddd" ]
        "#;
        let config: LintConfig = toml::from_slice(toml_bytes).unwrap();

        assert_eq!(
            config,
            LintConfig {
                allow: vec!["aaa".into()],
                warn: vec!["bbb".into()],
                deny: vec!["ccc".into()],
                forbid: vec!["ddd".into()],
            }
        );

        let lints = config.into_lints();
        let args = make_lint_arguments(lints).collect::<Vec<_>>().join(" ");
        // Ordering matters! deny -> warn -> allow is the intended behavior.
        assert_eq!(args, "-Fddd -Dccc -Wbbb -Aaaa");
    }

    #[test]
    fn parse_toml_3() {
        let toml_bytes = br#"
            inherit = true
            allow = [ "aaa" ]
            warn = [ "bbb" ]
            lints = [
                {
                    deny = ["ccc"]
                },
                {
                    forbid = [ "ddd" ]
                }
            ]
        "#;
        let config: CrankyConfig = toml::from_slice(toml_bytes).unwrap();
        assert!(config.inherit);
        let lints = config.flatten();
        let args = make_lint_arguments(lints).collect::<Vec<_>>().join(" ");

        // The inline lints (bbb, aaa) come first, followed by the list of lints in order.
        assert_eq!(args, "-Wbbb -Aaaa -Dccc -Fddd");
    }

    // Same as parse_toml_3, with different toml syntax.
    #[test]
    fn parse_toml_4() {
        let toml_bytes = br#"
            inherit = true
            allow = [ "aaa" ]
            warn = [ "bbb" ]
            [[lints]]
            deny = ["ccc"]
            [[lints]]
            forbid = [ "ddd" ]
        "#;
        let config: CrankyConfig = toml::from_slice(toml_bytes).unwrap();
        assert!(config.inherit);
        let lints = config.flatten();
        let args = make_lint_arguments(lints).collect::<Vec<_>>().join(" ");

        // The inline lints (bbb, aaa) come first, followed by the list of lints in order.
        assert_eq!(args, "-Wbbb -Aaaa -Dccc -Fddd");
    }
}
