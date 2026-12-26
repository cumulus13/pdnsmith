//! Profile file handling and connection setting resolution.

use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, process::Command};

use serde::Deserialize;

use crate::{Error, Result, cli::Global};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub default_profile: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub url: Option<String>,
    pub server_id: Option<String>,
    pub api_key: Option<String>,
    pub api_key_file: Option<PathBuf>,
    pub api_key_command: Option<Vec<String>>,
    pub timeout: Option<u64>,
    #[serde(default)]
    pub insecure: bool,
    pub ca_cert: Option<PathBuf>,
}

/// Fully resolved connection settings.
pub struct Settings {
    pub url: String,
    pub server_id: String,
    pub api_key: String,
    pub timeout: u64,
    pub insecure: bool,
    pub ca_cert: Option<PathBuf>,
}

pub fn default_path() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_CONFIG_HOME")
        .or_else(|| var("APPDATA"))
        .or_else(|| var("HOME").map(|h| h.join(".config")))
        .map(|d| d.join("pdnsmith").join("config.toml"))
}

pub fn path(global: &Global) -> Option<PathBuf> {
    global.config.clone().or_else(default_path)
}

pub fn load(global: &Global) -> Result<File> {
    let Some(path) = path(global) else {
        return Ok(File::default());
    };
    if !path.exists() {
        if global.config.is_some() {
            return Err(Error::Config(format!("{} does not exist", path.display())));
        }
        return Ok(File::default());
    }
    let text = fs::read_to_string(&path)?;
    let file: File = toml::from_str(&text)
        .map_err(|e| Error::Config(format!("{}: {}", path.display(), e.message())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let open = fs::metadata(&path)?.permissions().mode() & 0o077 != 0;
        if open && file.profiles.values().any(|p| p.api_key.is_some()) {
            eprintln!("warning: {} holds an API key; run chmod 600 on it", path.display());
        }
    }
    Ok(file)
}

fn read_secret(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path)
        .map_err(|e| Error::Config(format!("cannot read {}: {e}", path.display())))?;
    Ok(text.trim().to_owned())
}

fn run_secret(argv: &[String]) -> Result<String> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::Config("api_key_command is empty".into()))?;
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(Error::Config(format!("api_key_command failed: {}", out.status)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Precedence: flags and environment, then the selected profile, then defaults.
pub fn resolve(global: &Global) -> Result<Settings> {
    let mut file = load(global)?;
    let name = global.profile.clone().or_else(|| file.default_profile.clone());
    let profile = match name {
        Some(n) => file
            .profiles
            .remove(&n)
            .ok_or_else(|| Error::Config(format!("unknown profile '{n}'")))?,
        None => Profile::default(),
    };
    let api_key = if let Some(key) = &global.api_key {
        key.clone()
    } else if let Some(p) = &global.api_key_file {
        read_secret(p)?
    } else if let Some(key) = &profile.api_key {
        key.clone()
    } else if let Some(p) = &profile.api_key_file {
        read_secret(p)?
    } else if let Some(cmd) = &profile.api_key_command {
        run_secret(cmd)?
    } else {
        return Err(Error::Config("no API key: set PDNS_API_KEY or use a profile".into()));
    };
    Ok(Settings {
        url: global.url.clone().or(profile.url).unwrap_or_else(|| "http://127.0.0.1:8081".into()),
        server_id: global.server_id.clone().or(profile.server_id).unwrap_or_else(|| "localhost".into()),
        api_key,
        timeout: global.timeout.or(profile.timeout).unwrap_or(30),
        insecure: global.insecure || profile.insecure,
        ca_cert: global.ca_cert.clone().or(profile.ca_cert),
    })
}
