use std::{error::Error, path::PathBuf, time::Duration};

use css_core::infrastructure::config::{DatabaseConfig, S3Config, get_env_or};

pub struct Config {
    pub database: DatabaseConfig,
    pub s3: S3Config,
    pub worker: WorkerConfig,
}

pub struct WorkerConfig {
    pub lease: Duration,
    pub poll_interval: Duration,
    pub max_attempts: i32,
    pub retry_base: Duration,
    pub type_sniff_bytes: usize,
    pub tmp_dir: PathBuf,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            database: DatabaseConfig::from_env().map_err(|e| e.to_string())?,
            s3: S3Config::from_env().map_err(|e| e.to_string())?,
            worker: WorkerConfig::from_env()?,
        })
    }
}

impl WorkerConfig {
    fn from_env() -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            lease: Duration::from_secs(get_env_or("WORKER_LEASE_SECONDS", "300").parse()?),
            poll_interval: Duration::from_secs(
                get_env_or("WORKER_POLL_INTERVAL_SECONDS", "5").parse()?,
            ),
            max_attempts: get_env_or("WORKER_MAX_ATTEMPTS", "5").parse()?,
            retry_base: Duration::from_secs(get_env_or("WORKER_RETRY_BASE_SECONDS", "10").parse()?),
            type_sniff_bytes: get_env_or("WORKER_TYPE_SNIFF_BYTES", "8192").parse()?,
            tmp_dir: PathBuf::from(get_env_or("WORKER_TMP_DIR", "/tmp/css-worker")),
        })
    }
}
