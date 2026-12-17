//! Security headers

use std::sync::Arc;

use axum::http::{HeaderName, HeaderValue, header};
use axum::response::Response;

const SCRIPT_SRC: &str = "'self'";

const CSP: &str = "\
default-src 'self'; \
img-src 'self' data:; \
style-src 'self' 'unsafe-inline'; \
font-src 'self' data:; \
connect-src 'self'";

#[derive(Clone)]
pub struct Headers {
	inner: Arc<Vec<(HeaderName, HeaderValue)>>,
}

impl Headers {
	/// `frame_ancestors` are the origins allowed to embed the site besides
	/// itself, `script_hashes` inline scripts allowed (e.g. the preview of a
	/// demo and the script its proxy adds)
	pub fn new(frame_ancestors: &[String], script_hashes: &[String]) -> Self {
		let mut ancestors = vec!["'self'".to_string()];
		ancestors.extend(frame_ancestors.iter().cloned());
		let mut scripts = vec![SCRIPT_SRC.to_string()];
		scripts.extend(script_hashes.iter().map(|h| format!("'{h}'")));
		let csp = format!(
			"{CSP}; script-src {}; frame-ancestors {}",
			scripts.join(" "),
			ancestors.join(" ")
		);

		let mut headers = vec![
			(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000".into()),
			(header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
			(header::X_XSS_PROTECTION, "0".into()),
			(header::REFERRER_POLICY, "same-origin".into()),
			(header::CONTENT_SECURITY_POLICY, csp),
		];
		// browsers ignore it when frame-ancestors is set, but it can't
		// list other origins
		if frame_ancestors.is_empty() {
			headers.push((header::X_FRAME_OPTIONS, "SAMEORIGIN".into()));
		}

		Self {
			inner: Arc::new(
				headers
					.into_iter()
					.map(|(n, v)| (n, HeaderValue::from_str(&v).unwrap()))
					.collect(),
			),
		}
	}

	pub fn apply(&self, mut resp: Response) -> Response {
		let headers = resp.headers_mut();
		for (name, value) in self.inner.iter() {
			if !headers.contains_key(name) {
				headers.insert(name, value.clone());
			}
		}

		resp
	}
}
