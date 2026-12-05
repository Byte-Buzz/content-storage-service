use std::{error::Error, path::Path};

use css_core::{domain::models::ProcessingJobKind, infrastructure::logger::init_tracing};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::watch,
};

mod app;
mod config;
mod media;
mod transport;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    init_tracing();

    let config = config::Config::from_env()?;

    tracing::info!(
        s3_endpoint = %config.s3.endpoint,
        tmp_dir = %config.worker.tmp_dir.display(),
        lease_secs = config.worker.lease.as_secs(),
        poll_interval_secs = config.worker.poll_interval.as_secs(),
        max_attempts = config.worker.max_attempts,
        retry_base_secs = config.worker.retry_base.as_secs(),
        type_sniff_bytes = config.worker.type_sniff_bytes,
        "processor worker starting"
    );

    prepare_tmp_dir(&config.worker.tmp_dir)?;

    let app = app::App::try_new(&config).await?;

    let lease = config.worker.lease;
    let poll_interval = config.worker.poll_interval;

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut signal_rx = shutdown_rx.clone();

    let worker = async move {
        let mut ticker = tokio::time::interval(poll_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    match app
                        .repositories
                        .job_repository
                        .claim(&[ProcessingJobKind::Ingest], lease)
                        .await
                    {
                        Ok(Some(job)) => app.services.ingest_service.handle(&job).await,
                        Ok(None) => {}
                        Err(e) => tracing::error!(error = %e, "failed to claim a job"),
                    }
                }
                _ = signal_rx.changed() => break,
            }
        }
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };

    let shutdown_signal = async move {
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;

        tokio::select! {
            _ = sigterm.recv() => tracing::info!("SIGTERM received"),
            _ = sigint.recv() => tracing::info!("SIGINT received"),
        }

        let _ = shutdown_tx.send(true);
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };

    tokio::try_join!(worker, shutdown_signal)?;

    Ok(())
}

/// Clears leftovers from a previous run: after SIGKILL the temp files stay.
fn prepare_tmp_dir(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        std::fs::remove_dir_all(path)?;
    }
    std::fs::create_dir_all(path)
}
