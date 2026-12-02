use std::{ffi::OsString, path::Path};

use thiserror::Error;
use tokio::process::Command;

#[derive(Debug, Error)]
pub enum StripError {
    #[error("failed to run {tool}: {source}")]
    Unavailable {
        tool: &'static str,
        #[source]
        source: std::io::Error,
    },

    #[error("{tool} failed ({status}): {stderr}")]
    Invalid {
        tool: &'static str,
        status: std::process::ExitStatus,
        stderr: String,
    },

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub async fn strip_metadata(path: &Path, content_type: &str) -> Result<(), StripError> {
    let (is_ffmpeg, ext_flags) = match content_type {
        "video/mp4" | "video/quicktime" => (true, true),
        v if v.starts_with("video/") || v.starts_with("audio/") => (true, false),
        v if v.starts_with("image/") => (false, false),
        _ => return Ok(()),
    };

    if is_ffmpeg {
        strip_with_ffmpeg(path, ext_flags).await
    } else {
        strip_with_exiftool(path).await
    }
}

async fn strip_with_ffmpeg(path: &Path, faststart: bool) -> Result<(), StripError> {
    let mut out_name = OsString::from("stripped-");
    out_name.push(path.file_name().unwrap_or_default());
    let out_path = path.with_file_name(out_name);

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-y", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-map_metadata", "-1", "-map_chapters", "-1", "-c", "copy"]);

    if faststart {
        cmd.args(["-movflags", "+faststart"]);
    }

    let output = cmd
        .arg(&out_path)
        .output()
        .await
        .map_err(|source| StripError::Unavailable {
            tool: "ffmpeg",
            source,
        })?;

    if !output.status.success() {
        let _ = tokio::fs::remove_file(&out_path).await;
        return Err(StripError::Invalid {
            tool: "ffmpeg",
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    tokio::fs::rename(&out_path, path).await?;

    Ok(())
}

async fn strip_with_exiftool(path: &Path) -> Result<(), StripError> {
    let output = Command::new("exiftool")
        .args([
            "-overwrite_original",
            "-all=",
            "-tagsfromfile",
            "@",
            "-Orientation",
            "-ICC_Profile",
        ])
        .arg(path)
        .output()
        .await
        .map_err(|source| StripError::Unavailable {
            tool: "exiftool",
            source,
        })?;

    match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => {
            tracing::warn!(stderr = %String::from_utf8_lossy(&output.stderr).trim(), "exiftool finished with warnings");
            Ok(())
        }
        _ => Err(StripError::Invalid {
            tool: "exiftool",
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        }),
    }
}
