use crate::mca::export_world_zip;
use crate::terrain::{
    WorldManager, apply_area_operation, apply_brush_stroke, compute_world_overview,
    encode_overview_bin_gz, encode_viewport_bin_gz, query_viewport_grid,
};
use crate::types::{
    AreaOperationRequest, BrushStrokeRequest, CreateWorldRequest, ExportJobStatus,
    ExportWorldRequest, UpdateContinentsRequest, ViewportQuery,
};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Json};
use axum::routing::{get, post, put};
use axum::Router;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct AppState {
    pub world_manager: Arc<WorldManager>,
    pub export_jobs: Arc<Mutex<HashMap<String, ExportJobStatus>>>,
}

pub fn api_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/worlds", get(list_worlds).post(create_world))
        .route("/api/worlds/:id", get(get_world))
        .route("/api/worlds/:id/continents", put(update_continents))
        .route("/api/worlds/:id/overview", get(get_overview))
        .route("/api/worlds/:id/overview.bin", get(get_overview_bin))
        .route("/api/worlds/:id/viewport", get(get_viewport))
        .route("/api/worlds/:id/viewport.bin", get(get_viewport_bin))
        .route("/api/worlds/:id/area-op", post(run_area_op))
        .route("/api/worlds/:id/brush", post(run_brush))
        .route("/api/worlds/:id/undo", post(run_undo))
        .route("/api/worlds/:id/redo", post(run_redo))
        .route("/api/worlds/:id/export", post(start_export))
        .route("/api/exports/:job_id", get(get_export_status))
        .route("/api/exports/:job_id/download", get(download_export))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "engine": "TerraForge MC 2.0 (Rust)" }))
}

async fn list_worlds(State(state): State<Arc<AppState>>) -> Json<Value> {
    let worlds = state.world_manager.list_worlds();
    Json(json!({ "worlds": worlds }))
}

async fn create_world(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateWorldRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.world_manager.create_world(req) {
        Ok(cfg) => Ok(Json(json!({ "world": cfg }))),
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )),
    }
}

async fn get_world(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let cfg = world.lock().unwrap().config.clone();
    Ok(Json(json!({ "world": cfg })))
}

#[derive(serde::Deserialize)]
struct OverviewParams {
    grid_size: Option<usize>,
}

async fn get_overview(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<OverviewParams>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let grid = params.grid_size.unwrap_or(256);
    let res = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        compute_world_overview(&mut w, grid)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn get_viewport(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ViewportQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let res = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        query_viewport_grid(&mut w, &query)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn get_overview_bin(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<OverviewParams>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let grid = params.grid_size.unwrap_or(240);
    let gz = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let ov = {
            let mut w = world.lock().unwrap();
            compute_world_overview(&mut w, grid)?
        };
        encode_overview_bin_gz(&ov)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CONTENT_ENCODING, "gzip"),
        ],
        gz,
    ))
}

async fn get_viewport_bin(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ViewportQuery>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let gz = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let vp = {
            let mut w = world.lock().unwrap();
            query_viewport_grid(&mut w, &query)?
        };
        encode_viewport_bin_gz(&vp)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CONTENT_ENCODING, "gzip"),
        ],
        gz,
    ))
}

async fn update_continents(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateContinentsRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let clear = req.clear_edited_tiles.unwrap_or(false);
    let cfg = world
        .lock()
        .unwrap()
        .update_continental_rules(req.continental_rules, clear)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({ "world": cfg })))
}

async fn run_area_op(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<AreaOperationRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let touched = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        apply_area_operation(&mut w, &req)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({ "ok": true, "modified_tiles": touched })))
}

async fn run_brush(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<BrushStrokeRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let touched = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        apply_brush_stroke(&mut w, &req)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({ "ok": true, "modified_tiles": touched })))
}

async fn run_undo(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let changed = world
        .lock()
        .unwrap()
        .undo()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({ "ok": true, "changed": changed })))
}

async fn run_redo(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let changed = world
        .lock()
        .unwrap()
        .redo()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({ "ok": true, "changed": changed })))
}

async fn start_export(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<ExportWorldRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let job_id = Uuid::new_v4().to_string()[..10].to_string();
    let out_path = state
        .world_manager
        .data_dir
        .join("exports")
        .join(format!("{}_{}.zip", id, job_id));

    let status = ExportJobStatus {
        job_id: job_id.clone(),
        status: "running".to_string(),
        progress: 0.0,
        total_regions: 0,
        completed_regions: 0,
        download_url: None,
        error: None,
        file_size_bytes: None,
    };
    state
        .export_jobs
        .lock()
        .unwrap()
        .insert(job_id.clone(), status.clone());

    let jobs = state.export_jobs.clone();
    let jid = job_id.clone();
    tokio::task::spawn_blocking(move || {
        let res = {
            let mut w = world.lock().unwrap();
            export_world_zip(&mut w, &req, &out_path, |done, total| {
                let mut map = jobs.lock().unwrap();
                if let Some(st) = map.get_mut(&jid) {
                    st.completed_regions = done;
                    st.total_regions = total;
                    st.progress = if total > 0 { done as f32 / total as f32 } else { 1.0 };
                }
            })
        };

        let mut map = jobs.lock().unwrap();
        if let Some(st) = map.get_mut(&jid) {
            match res {
                Ok(()) => {
                    st.status = "completed".to_string();
                    st.progress = 1.0;
                    st.download_url = Some(format!("/api/exports/{}/download", jid));
                    st.file_size_bytes = std::fs::metadata(&out_path).ok().map(|m| m.len());
                }
                Err(e) => {
                    st.status = "failed".to_string();
                    st.error = Some(e.to_string());
                }
            }
        }
    });

    Ok(Json(serde_json::to_value(status).unwrap()))
}

async fn get_export_status(
    State(state): State<Arc<AppState>>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let map = state.export_jobs.lock().unwrap();
    let st = map
        .get(&job_id)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({ "error": "Export job not found" }))))?;
    Ok(Json(serde_json::to_value(st).unwrap()))
}

async fn download_export(
    State(state): State<Arc<AppState>>,
    Path(job_id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let exports_dir = state.world_manager.data_dir.join("exports");
    let mut found = None;
    if let Ok(entries) = std::fs::read_dir(&exports_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(&format!("_{}.zip", job_id)) {
                found = Some(e.path());
                break;
            }
        }
    }
    let path = found
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({ "error": "Export file not found" }))))?;
    let bytes = std::fs::read(&path)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    let filename = path.file_name().unwrap().to_string_lossy().to_string();
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename),
            ),
        ],
        bytes,
    ))
}
