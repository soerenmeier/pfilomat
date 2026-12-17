mod db;
mod devices;
mod error;
mod headers;
mod limit;
mod matches;
mod screens;
mod users;
mod webui;

use std::net::SocketAddr;

use axum::Router;
use axum::extract::{DefaultBodyLimit, FromRef};
use axum::http::{Method, header};
use axum::middleware::map_response;
use axum::routing::get;
use clap::{Parser, Subcommand};
use tokio::net::TcpListener;
use tokio::signal;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{self, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::db::Db;
use crate::devices::Devices;
use crate::headers::Headers;
use crate::matches::Matches;
use crate::screens::Screens;
use crate::users::Users;
use crate::webui::Webui;

#[derive(Debug, Parser)]
#[command(version)]
struct Args {
	#[arg(long, default_value = "pfilomat=info,warn")]
	tracing: String,
	#[arg(long)]
	enable_cors: bool,
	#[arg(long, default_value_t = default_dist_dir())]
	dist_dir: String,
	/// the app of the device, served under /app/
	#[arg(long, default_value_t = default_app_dir())]
	app_dir: String,
	/// only local by default: the proxy in front sets the client's ip
	/// (genco starts it with `--listen 127.0.0.1:$PORT`)
	#[arg(long, default_value = "127.0.0.1:8080")]
	listen: String,
	/// origins allowed to embed the site, e.g. the preview of a demo
	#[arg(long)]
	frame_ancestors: Vec<String>,
	/// hashes of inline scripts to allow, e.g. `sha256-...`
	#[arg(long)]
	script_hash: Vec<String>,
	/// the database with the users, devices and matches
	#[arg(long, default_value_t = default_db_path())]
	db: String,
	#[command(subcommand)]
	cmd: Option<Cmd>,
}

#[derive(Debug, Subcommand)]
enum Cmd {
	/// Add a user or change its name and password, reads the password from
	/// stdin
	AddUser {
		#[arg(long)]
		username: String,
		#[arg(long)]
		name: String,
		/// may add users and devices
		#[arg(long)]
		admin: bool,
	},
	/// Add a screen (or give it a new token) and print its token, see
	/// `screens`
	AddScreen {
		#[arg(long)]
		name: String,
	},
}

fn default_db_path() -> String {
	if cfg!(debug_assertions) {
		"../data/app.db".into()
	} else {
		"/data/app.db".into()
	}
}

fn default_dist_dir() -> String {
	if cfg!(debug_assertions) {
		"../webui/dist".into()
	} else {
		"dist".into()
	}
}

fn default_app_dir() -> String {
	if cfg!(debug_assertions) {
		"../app".into()
	} else {
		"app".into()
	}
}

#[derive(Clone)]
pub struct AppState {
	devices: Devices,
	matches: Matches,
	screens: Screens,
	users: Users,
	webui: Webui,
}

impl FromRef<AppState> for Devices {
	fn from_ref(state: &AppState) -> Self {
		state.devices.clone()
	}
}

impl FromRef<AppState> for Matches {
	fn from_ref(state: &AppState) -> Self {
		state.matches.clone()
	}
}

impl FromRef<AppState> for Screens {
	fn from_ref(state: &AppState) -> Self {
		state.screens.clone()
	}
}

impl FromRef<AppState> for Users {
	fn from_ref(state: &AppState) -> Self {
		state.users.clone()
	}
}

impl FromRef<AppState> for Webui {
	fn from_ref(state: &AppState) -> Self {
		state.webui.clone()
	}
}

fn create_app(state: AppState, headers: Headers, enable_cors: bool) -> Router {
	let api = Router::new()
		.route("/version", get(version))
		.merge(users::routes())
		.merge(devices::routes())
		.merge(matches::routes())
		.merge(screens::routes())
		// the requests are small, big bodies only cost memory
		.layer(DefaultBodyLimit::max(64 * 1024));

	let mut app = Router::new()
		.nest("/api", api)
		.merge(webui::routes())
		.layer(map_response(move |resp| {
			let headers = headers.clone();
			async move { headers.apply(resp) }
		}))
		.layer(CompressionLayer::new())
		.layer(TraceLayer::new_for_http());

	if enable_cors {
		app = app.layer(
			CorsLayer::new()
				.allow_origin(cors::Any)
				.allow_methods([
					Method::GET,
					Method::POST,
					Method::PUT,
					Method::DELETE,
					Method::OPTIONS,
				])
				.allow_headers([
					header::CONTENT_TYPE,
					header::AUTHORIZATION,
					"session-token".parse().unwrap(),
					"device-key".parse().unwrap(),
				]),
		);
	}

	app.with_state(state)
}

async fn version() -> axum::Json<serde_json::Value> {
	axum::Json(serde_json::json!({ "version": env!("CARGO_PKG_VERSION") }))
}

#[tokio::main]
async fn main() {
	let args = Args::parse();

	tracing_subscriber::fmt()
		.with_env_filter(args.tracing)
		.init();

	let db = Db::open(
		&args.db,
		&[
			users::SCHEMA,
			devices::SCHEMA,
			matches::SCHEMA,
			screens::SCHEMA,
		],
	);
	let users = Users::new(db.clone());
	let screens = Screens::new(db.clone());

	if let Some(Cmd::AddScreen { name }) = &args.cmd {
		let (screen, token) = screens
			.create_or_renew(name)
			.expect("could not add the screen");
		eprintln!("token of the screen {} (only shown now):", screen.name);
		println!("{token}");
		return;
	}

	if let Some(Cmd::AddUser {
		username,
		name,
		admin,
	}) = args.cmd
	{
		let mut password = String::new();
		std::io::stdin()
			.read_line(&mut password)
			.expect("could not read the password");
		let password = password.trim_end_matches(['\n', '\r']);
		assert!(password.len() >= 8, "the password needs 8+ characters");
		users
			.add(&username, &name, password, admin)
			.expect("could not add the user");
		println!("added {username}");
		return;
	}

	let state = AppState {
		devices: Devices::new(db.clone()),
		matches: Matches::new(db),
		screens,
		users,
		webui: Webui::new(&args.dist_dir, &args.app_dir),
	};

	let app = create_app(
		state,
		Headers::new(&args.frame_ancestors, &args.script_hash),
		args.enable_cors || cfg!(debug_assertions),
	);

	let listener = TcpListener::bind(&args.listen)
		.await
		.expect("failed to bind listen address");

	tracing::info!("listening on {}", args.listen);

	// the peer tells whether X-Real-IP comes from the proxy, see limit
	let app = app.into_make_service_with_connect_info::<SocketAddr>();
	axum::serve(listener, app)
		.with_graceful_shutdown(shutdown_signal())
		.await
		.unwrap();
}

async fn shutdown_signal() {
	let ctrl_c = async {
		signal::ctrl_c()
			.await
			.expect("failed to install Ctrl+C handler");
	};

	let terminate = async {
		signal::unix::signal(signal::unix::SignalKind::terminate())
			.expect("failed to install signal handler")
			.recv()
			.await;
	};

	tokio::select! {
		_ = ctrl_c => {},
		_ = terminate => {},
	}
}
