//! Serves the built webui and the app of the device
//!
//! Static files are served as is, every other path gets the index.html, the
//! webui routes itself. The app (what runs on the Surface) is plain files
//! under `/app/`.

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use tower::ServiceExt as _;
use tower_http::services::ServeDir;

use crate::AppState;

#[derive(Clone)]
pub struct Webui {
	dist_dir: String,
	app_dir: String,
	index: Arc<Option<String>>,
}

impl Webui {
	pub fn new(dist_dir: &str, app_dir: &str) -> Self {
		let index =
			std::fs::read_to_string(Path::new(dist_dir).join("index.html"));
		if index.is_err() {
			tracing::warn!("no webui found in {dist_dir}");
		}

		Self {
			dist_dir: dist_dir.into(),
			app_dir: app_dir.into(),
			index: Arc::new(index.ok()),
		}
	}
}

async fn index(State(webui): State<Webui>, req: Request<Body>) -> Response {
	let Some(index) = webui.index.as_ref() else {
		return StatusCode::NOT_FOUND.into_response();
	};

	let path = req.uri().path();
	if path.starts_with("/api/") {
		return StatusCode::NOT_FOUND.into_response();
	}
	if path != "/" && path != "/index.html" {
		let resp = ServeDir::new(&webui.dist_dir)
			.append_index_html_on_directories(false)
			.oneshot(req)
			.await
			.unwrap();
		if resp.status() != StatusCode::NOT_FOUND {
			return resp.map(Body::new);
		}
	}

	let mut resp = Html(index.clone()).into_response();
	let headers = resp.headers_mut();
	// only for the two of us, search engines shouldn't show it
	headers.insert(
		"x-robots-tag",
		HeaderValue::from_static("noindex, nofollow"),
	);
	headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
	resp
}

/// the app of the device, `/app/` is its index.html
async fn app(State(webui): State<Webui>, req: Request<Body>) -> Response {
	let (mut parts, body) = req.into_parts();
	let path = parts
		.uri
		.path()
		.strip_prefix("/app")
		.unwrap_or("")
		.to_string();
	let path = if path.is_empty() || path == "/" {
		"/index.html".to_string()
	} else {
		path
	};
	parts.uri = path.parse().unwrap_or_default();
	let mut resp = ServeDir::new(&webui.app_dir)
		.append_index_html_on_directories(false)
		.oneshot(Request::from_parts(parts, body))
		.await
		.unwrap()
		.map(Body::new);
	// the device should pick up a new version without a reload by hand
	resp.headers_mut()
		.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
	resp
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/", get(index))
		// relative paths in the app need the slash
		.route("/app", get(|| async { Redirect::permanent("/app/") }))
		.route("/app/", get(app))
		.route("/app/{*rest}", get(app))
		.route("/{*rest}", get(index))
}
