use crate::domain::models::ProcessingJobKind;

pub fn is_supported(kind: ProcessingJobKind, content_type: &str) -> bool {
    let content_type = content_type.trim().to_ascii_lowercase();

    match kind {
        ProcessingJobKind::Thumbnails => {
            content_type.starts_with("image/") && content_type != "image/svg+xml"
                || content_type.starts_with("video/")
        }
        ProcessingJobKind::Frames => {
            content_type.starts_with("video/") || content_type == "image/gif"
        }
        ProcessingJobKind::Transcode => content_type.starts_with("video/"),
        ProcessingJobKind::Ingest => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_cover_images_and_video() {
        assert!(is_supported(ProcessingJobKind::Thumbnails, "image/jpeg"));
        assert!(is_supported(ProcessingJobKind::Thumbnails, " IMAGE/JPEG "));
        assert!(is_supported(ProcessingJobKind::Thumbnails, "video/mp4"));
        assert!(!is_supported(
            ProcessingJobKind::Thumbnails,
            "image/svg+xml"
        ));
        assert!(!is_supported(
            ProcessingJobKind::Thumbnails,
            "application/pdf"
        ));
    }

    #[test]
    fn frames_cover_video_and_gif() {
        assert!(is_supported(ProcessingJobKind::Frames, "video/webm"));
        assert!(is_supported(ProcessingJobKind::Frames, "image/gif"));
        assert!(!is_supported(ProcessingJobKind::Frames, "image/png"));
    }

    #[test]
    fn transcode_covers_video_only() {
        assert!(is_supported(
            ProcessingJobKind::Transcode,
            "video/quicktime"
        ));
        assert!(!is_supported(ProcessingJobKind::Transcode, "audio/mpeg"));
        assert!(!is_supported(ProcessingJobKind::Transcode, "image/gif"));
    }

    #[test]
    fn ingest_is_never_a_child_task() {
        assert!(!is_supported(ProcessingJobKind::Ingest, "video/mp4"));
    }
}
