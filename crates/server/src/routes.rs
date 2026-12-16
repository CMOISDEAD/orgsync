use std::path::Path as FsPath;

use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use chrono::Local;
use tower_http::services::{ServeDir, ServeFile};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::error::{AppError, AppResult};
use crate::model::{
    ActiveClock, AgendaItem, AgendaQuery, CreateDocument, CreateNode, Device, DocumentDetail,
    DocumentRecord, DocumentSummary, ErrorBody, MoveNode, NodeAction, NodeDetail, NodeFilter,
    PullQuery, PullResponse, PushRequest, PushResponse, Review, ReviewQuery, Stats, StatsQuery,
};
use crate::store::Store;

#[derive(OpenApi)]
#[openapi(
    info(title = "orgsync", description = "Org-mode sync server"),
    paths(
        push, pull, list_documents, create_document, document, document_org, search_nodes,
        create_node, delete_node, node_action, move_node, agenda, stats, review, active_clock
    ),
    modifiers(&BearerToken),
    security(("token" = [])),
)]
pub struct ApiDoc;

struct BearerToken;

impl Modify for BearerToken {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "token",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
    }
}

pub fn openapi_json() -> String {
    ApiDoc::openapi()
        .to_pretty_json()
        .expect("openapi document serializes")
}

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
        .route("/nodes/{id}/move", post(move_node))
        .route("/agenda", get(agenda))
        .route("/stats", get(stats))
        .route("/review", get(review))
        .route("/clock", get(active_clock))
        .route_layer(middleware::from_fn_with_state(
            store.clone(),
            require_device,
        ));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/openapi.json", get(|| async { openapi_json() }))
        .nest("/v1", api)
        .with_state(store)
}

pub fn router_with_web(store: Store, web_dir: &FsPath) -> Router {
    let index = ServeFile::new(web_dir.join("index.html"));
    router(store).fallback_service(ServeDir::new(web_dir).fallback(index))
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

#[utoipa::path(post, path = "/v1/sync/push", tag = "sync", request_body = PushRequest,
    responses((status = 200, body = PushResponse), (status = 401, body = ErrorBody)))]
async fn push(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Json(request): Json<PushRequest>,
) -> AppResult<Json<PushResponse>> {
    let results = store.push(&device, request.mutations).await?;
    Ok(Json(PushResponse { results }))
}

#[utoipa::path(get, path = "/v1/sync/pull", tag = "sync", params(PullQuery),
    responses((status = 200, body = PullResponse), (status = 401, body = ErrorBody)))]
async fn pull(
    State(store): State<Store>,
    Query(query): Query<PullQuery>,
) -> AppResult<Json<PullResponse>> {
    Ok(Json(
        store.pull(query.since.unwrap_or(0), query.limit).await?,
    ))
}

#[utoipa::path(get, path = "/v1/documents", tag = "documents",
    responses((status = 200, body = Vec<DocumentSummary>)))]
async fn list_documents(State(store): State<Store>) -> AppResult<Json<Vec<DocumentSummary>>> {
    Ok(Json(store.list_documents().await?))
}

#[utoipa::path(post, path = "/v1/documents", tag = "documents", request_body = CreateDocument,
    responses((status = 201, body = DocumentRecord), (status = 400, body = ErrorBody)))]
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

#[utoipa::path(get, path = "/v1/documents/{id}", tag = "documents", params(("id" = String, Path)),
    responses((status = 200, body = DocumentDetail), (status = 404, body = ErrorBody)))]
async fn document(
    State(store): State<Store>,
    Path(id): Path<String>,
) -> AppResult<Json<DocumentDetail>> {
    Ok(Json(store.document_detail(&id).await?))
}

#[utoipa::path(get, path = "/v1/documents/{id}/org", tag = "documents", params(("id" = String, Path)),
    responses((status = 200, body = String, content_type = "text/plain"), (status = 404, body = ErrorBody)))]
async fn document_org(State(store): State<Store>, Path(id): Path<String>) -> AppResult<String> {
    store.render_document(&id).await
}

#[utoipa::path(get, path = "/v1/nodes", tag = "nodes", params(NodeFilter),
    responses((status = 200, body = Vec<NodeDetail>)))]
async fn search_nodes(
    State(store): State<Store>,
    Query(filter): Query<NodeFilter>,
) -> AppResult<Json<Vec<NodeDetail>>> {
    Ok(Json(store.search_nodes(filter).await?))
}

#[utoipa::path(post, path = "/v1/nodes", tag = "nodes", request_body = CreateNode,
    responses((status = 201, body = NodeDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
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

#[utoipa::path(delete, path = "/v1/nodes/{id}", tag = "nodes", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = ErrorBody)))]
async fn delete_node(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    store.delete_node(&device, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/nodes/{id}/actions", tag = "nodes", params(("id" = String, Path)),
    request_body = NodeAction,
    responses((status = 200, body = NodeDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn node_action(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
    Json(action): Json<NodeAction>,
) -> AppResult<Json<NodeDetail>> {
    let now = Local::now().naive_local();
    Ok(Json(store.apply_action(&device, &id, action, now).await?))
}

#[utoipa::path(post, path = "/v1/nodes/{id}/move", tag = "nodes", params(("id" = String, Path)),
    request_body = MoveNode,
    responses((status = 200, body = NodeDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn move_node(
    State(store): State<Store>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
    Json(request): Json<MoveNode>,
) -> AppResult<Json<NodeDetail>> {
    Ok(Json(store.move_node(&device, &id, request).await?))
}

#[utoipa::path(get, path = "/v1/agenda", tag = "agenda", params(AgendaQuery),
    responses((status = 200, body = Vec<AgendaItem>), (status = 400, body = ErrorBody)))]
async fn agenda(
    State(store): State<Store>,
    Query(query): Query<AgendaQuery>,
) -> AppResult<Json<Vec<AgendaItem>>> {
    let today = Local::now().date_naive();
    Ok(Json(store.agenda(query, today).await?))
}

#[utoipa::path(get, path = "/v1/stats", tag = "agenda", params(StatsQuery),
    responses((status = 200, body = Stats)))]
async fn stats(
    State(store): State<Store>,
    Query(query): Query<StatsQuery>,
) -> AppResult<Json<Stats>> {
    let today = query.today.unwrap_or_else(|| Local::now().date_naive());
    Ok(Json(store.stats(today, query.days.unwrap_or(14)).await?))
}

#[utoipa::path(get, path = "/v1/review", tag = "agenda", params(ReviewQuery),
    responses((status = 200, body = Review), (status = 400, body = ErrorBody)))]
async fn review(
    State(store): State<Store>,
    Query(query): Query<ReviewQuery>,
) -> AppResult<Json<Review>> {
    Ok(Json(store.review(query, Local::now().naive_local()).await?))
}

#[utoipa::path(get, path = "/v1/clock", tag = "nodes",
    responses((status = 200, body = Option<ActiveClock>)))]
async fn active_clock(State(store): State<Store>) -> AppResult<Json<Option<ActiveClock>>> {
    Ok(Json(store.active_clock().await?))
}
