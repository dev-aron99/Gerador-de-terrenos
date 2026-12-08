mod api;
mod mca;
mod noise;
mod terrain;
mod types;
#[cfg(test)]
mod tests;

use crate::api::{AppState, api_router};
use crate::terrain::WorldManager;
use axum::Router;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "terraforge_backend=info,tower_http=info".to_string()),
        )
        .init();

    let data_dir = std::env::var("DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data"));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let static_dir_env = std::env::var("STATIC_DIR").unwrap_or_else(|_| "<none>".to_string());
    println!(
        "TerraForge MC starting on 0.0.0.0:{} (DATA_DIR={}, STATIC_DIR={})",
        port,
        data_dir.display(),
        static_dir_env
    );

    let world_manager = Arc::new(WorldManager::new(data_dir)?);
    let default_world = world_manager.ensure_default_world()?;
    tracing::info!(
        "Loaded TerraForge MC Engine. Default world: '{}' ({}x{} blocks, id={})",
        default_world.name,
        default_world.size_blocks,
        default_world.size_blocks,
        default_world.id
    );

    let state = Arc::new(AppState {
        world_manager,
        export_jobs: Arc::new(Mutex::new(HashMap::new())),
    });

    let mut app = api_router(state).layer(CorsLayer::permissive());

    // In VPS production mode, serve compiled React frontend if STATIC_DIR exists
    if let Ok(static_dir) = std::env::var("STATIC_DIR") {
        let static_path = PathBuf::from(static_dir);
        if static_path.exists() {
            let index = static_path.join("index.html");
            app = app.fallback_service(
                ServeDir::new(static_path).not_found_service(ServeFile::new(index)),
            );
        }
    }

    if let Ok(base_path) = std::env::var("BASE_PATH") {
        let base_path = base_path.trim_matches('/');
        if !base_path.is_empty() {
            app = Router::new().nest(&format!("/{}", base_path), app);
        }
    }

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("TerraForge MC backend listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
