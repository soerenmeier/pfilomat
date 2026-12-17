use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error, Clone, Serialize)]
#[serde(tag = "type", content = "detail", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Error {
	#[error("Benutzername oder Passwort falsch")]
	LoginIncorrect,
	#[error("Zu viele falsche Passwörter, versuch es in 15 Minuten wieder")]
	TooManyFails,
	#[error("Bitte melde dich an")]
	MissingSessionToken,
	#[error("Die Sitzung ist abgelaufen")]
	InvalidSessionToken,
	#[error("Zu viele falsche Codes, versuch es in 15 Minuten wieder")]
	TooManyCodes,
	#[error("Gerade zu viele Anmeldungen, versuch es gleich nochmal")]
	Busy,
	#[error("Dafür fehlen dir die Rechte")]
	Forbidden,
	#[error("Das Gerät ist nicht verbunden")]
	InvalidDeviceKey,
	#[error("Nicht gefunden")]
	NotFound,
	/// the detail says what is wrong, for the user
	#[error("{0}")]
	Invalid(String),
	/// the detail is only logged
	#[error("Internal server error")]
	Internal(String),
}

impl Error {
	pub fn status_code(&self) -> StatusCode {
		match self {
			Self::LoginIncorrect
			| Self::MissingSessionToken
			| Self::InvalidSessionToken
			| Self::InvalidDeviceKey => StatusCode::UNAUTHORIZED,
			Self::Forbidden => StatusCode::FORBIDDEN,
			Self::NotFound => StatusCode::NOT_FOUND,
			Self::Invalid(_) => StatusCode::BAD_REQUEST,
			Self::TooManyFails | Self::TooManyCodes | Self::Busy => {
				StatusCode::TOO_MANY_REQUESTS
			}
			Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
		}
	}
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
	message: String,
	error: Error,
}

impl IntoResponse for Error {
	fn into_response(self) -> Response {
		// the detail is for the log, not for the client
		let error = match self {
			Self::Internal(detail) => {
				tracing::error!("internal error: {detail}");
				Self::Internal(String::new())
			}
			e => e,
		};
		(
			error.status_code(),
			Json(ErrorResponse {
				message: error.to_string(),
				error,
			}),
		)
			.into_response()
	}
}

impl From<rusqlite::Error> for Error {
	fn from(e: rusqlite::Error) -> Self {
		Self::Internal(e.to_string())
	}
}
