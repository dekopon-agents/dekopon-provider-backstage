use dekopon_provider_sdk::provider::{Code, Failure, HttpError, HttpErrorCode};
use serde::Deserialize;
use std::borrow::Cow;
use std::fmt;

#[derive(Debug)]
pub struct ProviderError {
    code: Code,
    message: Cow<'static, str>,
}

impl ProviderError {
    const fn fixed(code: Code, message: &'static str) -> Self {
        Self {
            code,
            message: Cow::Borrowed(message),
        }
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Failure for ProviderError {
    fn code(&self) -> Code {
        self.code
    }
}

pub(crate) fn missing_base_url() -> ProviderError {
    ProviderError::fixed(
        Code::INVALID_SETTINGS,
        "backstage: Set providerSettings.backstage.baseUrl to your Backstage URL",
    )
}

pub(crate) fn request_failed() -> ProviderError {
    ProviderError::fixed(
        Code::new("request-failed"),
        "backstage: could not build the request from the configured base URL",
    )
}

pub(crate) fn output_closed() -> ProviderError {
    ProviderError::fixed(
        Code::new("output-closed").exiting(141),
        "backstage: stdout reader closed",
    )
}

pub(crate) fn invalid_response() -> ProviderError {
    ProviderError::fixed(
        Code::new("invalid-response"),
        "backstage: the action answered without an {\"output\": …} JSON body",
    )
}

pub(crate) fn transport(failure: &HttpError) -> ProviderError {
    let (code, message) = match failure.code {
        HttpErrorCode::Timeout => (
            "timeout",
            "backstage: the request timed out; retry once or narrow it",
        ),
        HttpErrorCode::ResponseTooLarge => (
            "response-too-large",
            "backstage: the answer exceeded the broker's response limit; lower limit or read fewer pages",
        ),
        HttpErrorCode::Denied | HttpErrorCode::HostCallLimit => {
            ("denied", "backstage: the broker did not allow this request")
        }
        _ => (
            "http-failed",
            "backstage: the broker could not reach Backstage",
        ),
    };
    ProviderError::fixed(Code::new(code), message)
}

#[derive(Deserialize)]
struct Body {
    error: Detail,
}

#[derive(Deserialize)]
struct Detail {
    message: String,
}

pub(crate) fn status(status: u16, body: &[u8]) -> ProviderError {
    let (code, summary) = match status {
        400 => (
            Code::INVALID_INPUT,
            "backstage rejected the input; correct the fields and retry",
        ),
        401 => (
            Code::new("unauthorized"),
            "backstage refused the broker's signed token for this route; retrying will not help",
        ),
        403 => (
            Code::new("forbidden"),
            "backstage does not allow this route to call this action",
        ),
        404 => (
            Code::new("not-found"),
            "backstage found nothing at that reference; check the entity and path against a list_docs or retrieve result",
        ),
        429 => (
            Code::new("rate-limited"),
            "backstage is rate-limiting; wait before retrying",
        ),
        _ => (
            Code::new("upstream-error"),
            "backstage failed to answer; retry later",
        ),
    };
    let message = match serde_json::from_slice::<Body>(body) {
        Ok(Body {
            error: Detail { message },
        }) if !message.is_empty() => format!("{summary} ({status}: {message})"),
        _ => format!("{summary} ({status})"),
    };
    ProviderError {
        code,
        message: Cow::Owned(message),
    }
}
