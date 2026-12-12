#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    TooLarge,
    TypeNotAccepted,
    TypeUnverified,
    MediaError,
    AppNotFound,
}

impl RejectReason {
    pub fn as_str(self) -> &'static str {
        match self {
            RejectReason::TooLarge => "file exceeds max size",
            RejectReason::TypeNotAccepted => "content type is not accepted",
            RejectReason::TypeUnverified => "could not verify content type",
            RejectReason::MediaError => "media tool rejected the file",
            RejectReason::AppNotFound => "app not found",
        }
    }
}

impl std::fmt::Display for RejectReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
