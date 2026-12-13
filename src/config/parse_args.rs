use clap::Parser;
use serde::Deserialize;

use super::DEFAULT_LOG_LENGTH;

#[derive(Parser, Debug, Clone, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
#[command(version, about)]
pub struct Args {
    /// Attempt to colorize the logs, conflicts with "-r"
    #[clap(short = 'c', conflicts_with = "raw")]
    pub color: bool,

    /// Show raw logs, default is to remove ansi formatting, conflicts with "-c"
    #[clap(short = 'r', conflicts_with = "color")]
    pub raw: bool,

    /// Remove timestamps from Docker logs
    #[clap(short = 't')]
    pub timestamp: bool,

    /// Won't draw gui - for debugging - mostly pointless
    #[clap(short = 'g')]
    pub gui: bool,

    /// Show self when running as a docker container
    #[clap(short = 's')]
    pub show_self: bool,

    /// Docker update interval in ms, minimum effectively 1000
    #[clap(short = 'd', value_name = "ms", default_value_t = 1000)]
    pub docker_interval: u32,

    /// Maximum number of log lines initially stored & displayed for each container. 0 as infinite
    #[clap(short = 'l', value_name = "length", default_value_t = DEFAULT_LOG_LENGTH)]
    pub log_length: usize,

    /// Docker host, defaults to `/var/run/docker.sock`
    #[clap(long, short = None)]
    pub host: Option<String>,

    /// Do not include stderr output in logs
    #[clap(long = "no-stderr")]
    pub no_std_err: bool,

    /// Read only mode, disable container modification
    #[clap(long = "read-only", visible_alias = "ro")]
    pub read_only: bool,

    /// Display the container logs timestamp with a given timezone, default is UTC
    #[clap(long="timezone", short = None)]
    pub timezone: Option<String>,

    /// Directory for saving exported logs, defaults to `$HOME`
    #[clap(long="save-dir", short = None)]
    pub save_dir: Option<String>,

    /// Path to a config file, readable as TOML, JSONC, or JSON
    #[clap(long="config-file", short = None)]
    pub config_file: Option<String>,

    /// Force use of docker cli when execing into containers
    #[clap(long="use-cli", short = None)]
    pub use_cli: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            color: false,
            config_file: None,
            docker_interval: 1000,
            gui: true,
            host: None,
            log_length: DEFAULT_LOG_LENGTH,
            no_std_err: true,
            raw: false,
            read_only: false,
            save_dir: None,
            show_self: false,
            timestamp: true,
            timezone: None,
            use_cli: false,
        }
    }
}
