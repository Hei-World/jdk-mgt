use crate::error::{JvmzError, Result};
use indicatif::{ProgressBar, ProgressStyle};
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::io::AsyncWriteExt;
use futures_util::StreamExt;

/// 下载文件并显示进度条
pub async fn download_file(url: &str, dest: &Path) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent("jvmz/0.1.0")
        .build()
        .map_err(JvmzError::Network)?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(JvmzError::Network)?;

    let total_size = response.content_length().unwrap_or(0);

    let pb = ProgressBar::new(total_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{msg:.green} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})")
            .unwrap()
            .progress_chars("=> "),
    );
    pb.set_message("下载中");

    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(JvmzError::Io)?;

    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(JvmzError::Network)?;
        file.write_all(&chunk)
            .await
            .map_err(JvmzError::Io)?;

        downloaded += chunk.len() as u64;
        pb.set_position(downloaded);
    }

    pb.finish_with_message("下载完成");
    Ok(())
}

/// 计算文件的 SHA256 校验和
pub async fn sha256_checksum(path: &Path) -> Result<String> {
    let data = tokio::fs::read(path).await.map_err(JvmzError::Io)?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let result = hasher.finalize();
    Ok(format!("{:x}", result))
}

/// 校验 checksum（支持 sha256: 前缀格式）
pub fn verify_checksum(actual: &str, expected: &str) -> Result<()> {
    let expected_clean = expected
        .strip_prefix("sha256:")
        .unwrap_or(expected)
        .trim()
        .to_lowercase();

    let actual_clean = actual.trim().to_lowercase();

    if actual_clean != expected_clean {
        return Err(JvmzError::ChecksumMismatch {
            expected: expected_clean,
            actual: actual_clean,
        });
    }

    Ok(())
}

/// 解压 tar.gz 文件到目标目录（使用 spawn_blocking 避免阻塞异步运行时）
pub async fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<()> {
    let archive_path = archive.to_path_buf();
    let dest_path = dest.to_path_buf();

    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&archive_path)
            .map_err(|e| JvmzError::Io(e))?;
        let decoder = flate2::read::GzDecoder::new(file);
        let mut archive = tar::Archive::new(decoder);

        std::fs::create_dir_all(&dest_path)
            .map_err(JvmzError::Io)?;

        let entries = archive
            .entries()
            .map_err(|e| {
                JvmzError::Extraction(format!("读取压缩包失败: {}", e))
            })?;

        for entry_result in entries {
            let mut entry = entry_result
                .map_err(|e| JvmzError::Extraction(format!("读取条目失败: {}", e)))?;
            let path = entry.path().map_err(|e| {
                JvmzError::Extraction(format!("读取路径失败: {}", e))
            })?;

            // 保留原始目录结构，由 find_jdk_root 处理不同格式
            let target = dest_path.join(&path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(JvmzError::Io)?;
            }
            entry.unpack(&target)
                .map_err(|e| JvmzError::Extraction(format!("解压失败: {}", e)))?;
        }

        Ok::<_, JvmzError>(())
    })
    .await
    .map_err(|e| JvmzError::Extraction(format!("解压任务被取消: {}", e)))??;

    Ok(())
}
