use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use chrono::Local;

use crate::error::{AppError, AppResult};
use crate::model::{
    AgendaItem, AgendaQuery, CreateDocument, CreateNode, Device, DocumentDetail, DocumentRecord,
    DocumentSummary, NodeAction, NodeDetail, NodeFilter, PullQuery, PullResponse, PushRequest,
    PushResponse,
};
use crate::store::Store;

pub fn router(store: Store) -> Router {
    let api = Router::new()
        .route("/sync/push", post(push))
        .route("/sync/pull", get(pull))
        .route("/documents", get(list_documents).post(create_document))
        .route("/documents/{id}", get(document))
        .route("/documents/{id}/org", get(document_org))
        .route("/nodes", get(search_nodes).post(create_node))
        .route("/nodes/{id}", delete(delete_node))
        .route("/nodes/{id}/actions", post(node_action))
        .route("/agenda", get(agenda))
        .route_layer(middleware::from_fn_with_state(
            store.clone(),
            require_device,
        ));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .nest("/v1", api)
        .with_state(store)
}

async fn require_device(
    State(store): State<Store>,
    mut request: Request,
    next: Next,
) -> AppResult<Response> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;
    let device = store
        .authenticate(token)
        .await?
        .ok_or(AppError::Unauthorized)?;
    request.extensions_mut().insert(device);
    Ok(next.run(request).await)
}

async fn push(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Json(request): Json<PushRequest>,
) -> AppResult<Json<PushResponse>> {
    let results = store.push(&device, request.mutations).await?;
    Ok(Json(PushResponse { results }))
}

async fn pull(
    State(store): State<Store>,
    Query(query): Query<PullQuery>,
) -> AppResult<Json<PullResponse>> {
    Ok(Json(
        store.pull(query.since.unwrap_or(0), query.limit).await?,
    ))
}

async fn list_documents(State(store): State<Store>) -> AppResult<Json<Vec<DocumentSummary>>> {
    Ok(Json(store.list_documents().await?))
}

async fn create_document(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Json(request): Json<CreateDocument>,
) -> AppResult<(StatusCode, Json<DocumentRecord>)> {
    Ok((
        StatusCode::CREATED,
        Json(store.create_document(&device, request).await?),
    ))
}

async fn document(
    State(store): State<Store>,
    Path(id): Path<String>,
) -> AppResult<Json<DocumentDetail>> {
    Ok(Json(store.document_detail(&id).await?))
}

async fn document_org(State(store): State<Store>, Path(id): Path<String>) -> AppResult<String> {
    store.render_document(&id).await
}

async fn search_nodes(
    State(store): State<Store>,
    Query(filter): Query<NodeFilter>,
) -> AppResult<Json<Vec<NodeDetail>>> {
    Ok(Json(store.search_nodes(filter).await?))
}

async fn create_node(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Json(request): Json<CreateNode>,
) -> AppResult<(StatusCode, Json<NodeDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(store.create_node(&device, request).await?),
    ))
}

async fn delete_node(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    store.delete_node(&device, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn node_action(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
    Json(action): Json<NodeAction>,
) -> AppResult<Json<NodeDetail>> {
    let now = Local::now().naive_local();
    Ok(Json(store.apply_action(&device, &id, action, now).await?))
}

async fn agenda(
    State(store): State<Store>,
    Query(query): Query<AgendaQuery>,
) -> AppResult<Json<Vec<AgendaItem>>> {
    let today = Local::now().date_naive();
    Ok(Json(store.agenda(query, today).await?))
}
