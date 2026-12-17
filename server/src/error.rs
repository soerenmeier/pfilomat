use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error, Clone, Serialize)]
#[serde(tag = "type", content = "detail", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Error {
	#[error("Wrong username or password")]
	LoginIncorrect,
	#[error("Too many wrong passwords, try again in 15 minutes")]
	TooManyFails,
	#[error("Please log in")]
	MissingSessionToken,
	#[error("The session has expired")]
	InvalidSessionToken,
	#[error("Too many wrong codes, try again in 15 minutes")]
	TooManyCodes,
	#[error("Too many logins right now, try again in a moment")]
	Busy,
	#[error("You don't have the rights for that")]
	Forbidden,
	#[error("The device isn't connected")]
	InvalidDeviceKey,
	#[error("The screen token is wrong")]
	InvalidScreenToken,
	#[error("Not found")]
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
			| Self::InvalidDeviceKey
			| Self::InvalidScreenToken => StatusCode::UNAUTHORIZED,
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
