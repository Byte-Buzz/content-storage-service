use std::error::Error;

use css_core::{
    infrastructure::{database::create_pg_pool, storage::create_s3_client},
    repository::Repositories,
};

use crate::config::Config;

pub mod service;

pub struct App {
    pub repositories: Repositories,
    pub services: service::Services,
}

impl App {
    pub async fn try_new(config: &Config) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let pg_pool = create_pg_pool(&config.database).await?;
        tracing::info!(pool_size = pg_pool.size(), "database pool ready");
        let s3_client = create_s3_client(&config.s3, config.s3.endpoint.clone()).await;
        tracing::info!("S3 client is ready");

        let repositories = Repositories::new(pg_pool, s3_client.clone(), s3_client, &config.s3);

        Ok(Self {
            services: service::Services::new(repositories.clone(), config),
            repositories,
        })
    }
}
