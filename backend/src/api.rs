use crate::mca::{build_export_manifest, build_region_mca, export_world_zip};
use crate::terrain::{
    WorldManager, apply_area_operation, apply_brush_stroke, compute_world_overview,
    encode_overview_bin_gz, encode_viewport_bin_gz, query_viewport_grid,
};
use crate::types::{
    AreaOperationRequest, BrushStrokeRequest, CreateWorldRequest, ExportJobStatus,
    ExportRegionRequest, ExportWorldRequest, UpdateBiomeRulesRequest, UpdateContinentsRequest,
    ViewportQuery,
};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::response::{IntoResponse, Json};
use axum::routing::{delete, get, post, put};
use axum::Router;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path as StdPath, PathBuf};
use std::sync::{Arc, Mutex};
use tower_http::services::ServeFile;
use uuid::Uuid;

pub struct AppState {
    pub world_manager: Arc<WorldManager>,
    pub export_jobs: Arc<Mutex<HashMap<String, ExportJobStatus>>>,
}

pub fn api_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/storage", get(get_storage_info))
        .route("/api/exports", delete(clear_exports))
        .route("/api/worlds", get(list_worlds).post(create_world))
        .route("/api/worlds/:id", get(get_world))
        .route("/api/worlds/:id/continents", put(update_continents))
        .route("/api/worlds/:id/biome-rules", put(update_biome_rules))
        .route("/api/worlds/:id/overview", get(get_overview))
        .route("/api/worlds/:id/overview.bin", get(get_overview_bin))
        .route("/api/worlds/:id/viewport", get(get_viewport))
        .route("/api/worlds/:id/viewport.bin", get(get_viewport_bin))
        .route("/api/worlds/:id/area-op", post(run_area_op))
        .route("/api/worlds/:id/brush", post(run_brush))
        .route("/api/worlds/:id/undo", post(run_undo))
        .route("/api/worlds/:id/redo", post(run_redo))
        .route("/api/worlds/:id/export", post(start_export))
        .route("/api/worlds/:id/export/manifest", post(generate_export_manifest))
        .route("/api/worlds/:id/export/region", post(generate_export_region))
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

async fn update_biome_rules(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateBiomeRulesRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let cfg = world
        .lock()
        .unwrap()
        .update_biome_rules(req.biome_rules)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))))?;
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

pub fn cleanup_exports_dir(exports_dir: &StdPath, keep_job_ids: &HashSet<String>) -> (usize, u64) {
    let mut removed = 0_usize;
    let mut freed = 0_u64;
    if let Ok(entries) = std::fs::read_dir(exports_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let keep = keep_job_ids
                .iter()
                .any(|jid| name.ends_with(&format!("_{}.zip", jid)));
            if keep {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&p).is_ok() {
                removed += 1;
                freed += size;
            }
        }
    }
    (removed, freed)
}

fn dir_size_bytes(root: &StdPath) -> (usize, u64) {
    let mut count = 0_usize;
    let mut bytes = 0_u64;
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.is_file() {
                    count += 1;
                    bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                }
            }
        }
    }
    (count, bytes)
}

#[cfg(unix)]
fn compute_free_disk_bytes(path: &StdPath) -> Option<u64> {
    let out = std::process::Command::new("df")
        .args(["-Pk", &path.to_string_lossy()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let data_line = text.lines().nth(1)?;
    let avail_kb: u64 = data_line.split_whitespace().nth(3)?.parse().ok()?;
    Some(avail_kb.saturating_mul(1024))
}

#[cfg(not(unix))]
fn compute_free_disk_bytes(_path: &StdPath) -> Option<u64> {
    None
}

async fn get_storage_info(State(state): State<Arc<AppState>>) -> Json<Value> {
    let data_dir = state.world_manager.data_dir.clone();
    let res = tokio::task::spawn_blocking(move || {
        let (exports_count, exports_bytes) = dir_size_bytes(&data_dir.join("exports"));
        let (_, worlds_bytes) = dir_size_bytes(&data_dir.join("worlds"));
        let free_bytes = compute_free_disk_bytes(&data_dir);
        json!({
            "exports_count": exports_count,
            "exports_bytes": exports_bytes,
            "worlds_bytes": worlds_bytes,
            "free_bytes": free_bytes,
        })
    })
    .await
    .unwrap_or_else(|_| json!({ "exports_count": 0, "exports_bytes": 0, "worlds_bytes": 0, "free_bytes": null }));
    Json(res)
}

async fn clear_exports(State(state): State<Arc<AppState>>) -> Json<Value> {
    let running_ids: HashSet<String> = {
        let map = state.export_jobs.lock().unwrap();
        map.values()
            .filter(|st| st.status == "running")
            .map(|st| st.job_id.clone())
            .collect()
    };
    let exports_dir = state.world_manager.data_dir.join("exports");
    let (removed, freed) = cleanup_exports_dir(&exports_dir, &running_ids);
    Json(json!({ "removed_count": removed, "freed_bytes": freed }))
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
    let exports_dir = state.world_manager.data_dir.join("exports");
    let _ = std::fs::create_dir_all(&exports_dir);

    // Purge completed/stale .zip archives before starting a new export to preserve VPS disk space
    let running_ids: HashSet<String> = {
        let map = state.export_jobs.lock().unwrap();
        map.values()
            .filter(|st| st.status == "running")
            .map(|st| st.job_id.clone())
            .collect()
    };
    let _ = cleanup_exports_dir(&exports_dir, &running_ids);

    let job_id = Uuid::new_v4().to_string()[..10].to_string();
    let out_path = exports_dir.join(format!("{}_{}.zip", id, job_id));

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
                    let _ = std::fs::remove_file(&out_path);
                    st.status = "failed".to_string();
                    st.error = Some(e.to_string());
                }
            }
        }
    });

    Ok(Json(serde_json::to_value(status).unwrap()))
}

async fn generate_export_manifest(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<ExportWorldRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;
    let manifest = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        build_export_manifest(&mut w, &req)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok(Json(serde_json::to_value(manifest).unwrap()))
}

async fn generate_export_region(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<ExportRegionRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let world = state
        .world_manager
        .get_world(&id)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))))?;

    let mca_bytes = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let (tile, min_y, max_y, seed) = {
            let mut w = world.lock().unwrap();
            let cfg = &w.config;
            let min_y = cfg.min_y;
            let max_y = cfg.max_y;
            let seed = cfg.seed;
            let tile = w.get_or_load_tile(req.tx, req.tz)?;
            (tile, min_y, max_y, seed)
        };
        build_region_mca(
            &tile,
            min_y,
            max_y,
            seed,
            req.include_vegetation,
            &req.underground,
        )
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((
        [(header::CONTENT_TYPE, "application/octet-stream".to_string())],
        mca_bytes,
    ))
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

    let filename = path.file_name().unwrap().to_string_lossy().to_string();
    let req = Request::new(Body::empty());
    let mut resp = ServeFile::new(&path)
        .try_call(req)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    if let Ok(val) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }
    Ok(resp.into_response())
}
