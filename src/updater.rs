use std::io::Read;
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config::AppConfig;

const RELEASES_LATEST_URL: &str = "https://api.github.com/repos/ilanzgx/SpecScan/releases/latest";
const ASSET_NAME: &str = "SpecScan-windows-x64.exe";
const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
const SIG_NAME: &str = "SpecScan-windows-x64.exe.minisig";
const CHECK_INTERVAL_SECS: u64 = 24 * 3600;

/// Optional minisign public key; when empty, only SHA-256 is verified.
const MINISIGN_PUBKEY: &str = "";

#[derive(Debug, Clone)]
pub enum UpdaterStatus {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        download_url: String,
        checksums_url: Option<String>,
        sig_url: Option<String>,
    },
    Installing,
    Installed,
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn should_check_now(config: &AppConfig) -> bool {
    if !config.auto_update_enabled {
        return false;
    }
    let now = unix_now();
    now.saturating_sub(config.last_update_check_unix) >= CHECK_INTERVAL_SECS
}

pub fn spawn_check_update(notify: impl Fn() + Send + 'static, tx: Sender<UpdaterStatus>) {
    std::thread::Builder::new()
        .name("specscan-updater-check".to_string())
        .spawn(move || {
            let _ = tx.send(UpdaterStatus::Checking);
            notify();

            let result = check_latest_release(env!("CARGO_PKG_VERSION"));
            if !matches!(result, UpdaterStatus::Error(_)) {
                let mut cfg = AppConfig::load();
                cfg.last_update_check_unix = unix_now();
                cfg.save();
            }
            let _ = tx.send(result);
            notify();
        })
        .expect("Falha ao criar thread de updater");
}

fn check_latest_release(current_version_str: &str) -> UpdaterStatus {
    let agent = ureq::Agent::new_with_defaults();
    let resp = agent
        .get(RELEASES_LATEST_URL)
        .header("User-Agent", &format!("SpecScan/{current_version_str}"))
        .header("Accept", "application/vnd.github+json")
        .call();

    let mut response = match resp {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(403 | 429)) => {
            return UpdaterStatus::Error("Limite de requisições da API do GitHub atingido".into());
        }
        Err(e) => {
            log::warn!("Falha ao checar updates: {e}");
            return UpdaterStatus::Error(format!("Sem conexão com GitHub: {e}"));
        }
    };

    let release: GitHubRelease = match response.body_mut().read_json() {
        Ok(r) => r,
        Err(e) => return UpdaterStatus::Error(format!("Resposta inválida do GitHub: {e}")),
    };

    evaluate_release(&release, current_version_str)
}

fn evaluate_release(release: &GitHubRelease, current_version_str: &str) -> UpdaterStatus {
    let remote_str = release.tag_name.trim_start_matches('v');
    let Ok(remote_ver) = Version::parse(remote_str) else {
        return UpdaterStatus::Error(format!("Versão remota inválida: {}", release.tag_name));
    };
    let Ok(local_ver) = Version::parse(current_version_str) else {
        return UpdaterStatus::UpToDate;
    };

    if remote_ver <= local_ver {
        return UpdaterStatus::UpToDate;
    }

    let Some(exe_asset) = release.assets.iter().find(|a| a.name == ASSET_NAME) else {
        return UpdaterStatus::UpToDate;
    };
    let checksums_url = release
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_NAME)
        .map(|a| a.browser_download_url.clone());
    let sig_url = release
        .assets
        .iter()
        .find(|a| a.name == SIG_NAME)
        .map(|a| a.browser_download_url.clone());

    UpdaterStatus::Available {
        version: remote_ver.to_string(),
        download_url: exe_asset.browser_download_url.clone(),
        checksums_url,
        sig_url,
    }
}

pub fn spawn_install_update(
    notify: impl Fn() + Send + 'static,
    download_url: String,
    checksums_url: Option<String>,
    sig_url: Option<String>,
    tx: Sender<UpdaterStatus>,
) {
    std::thread::Builder::new()
        .name("specscan-updater-install".to_string())
        .spawn(move || {
            let _ = tx.send(UpdaterStatus::Installing);
            notify();

            match download_verify_and_replace(
                &download_url,
                checksums_url.as_deref(),
                sig_url.as_deref(),
            ) {
                Ok(()) => {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    let _ = tx.send(UpdaterStatus::Installed);
                    notify();
                }
                Err(e) => {
                    log::error!("Erro ao instalar atualização: {e}");
                    let _ = tx.send(UpdaterStatus::Error(e));
                    notify();
                }
            }
        })
        .expect("Falha ao criar thread de instalação de update");
}

fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::Agent::new_with_defaults();
    let mut resp = agent
        .get(url)
        .header(
            "User-Agent",
            &format!("SpecScan/{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| format!("Falha ao baixar {url}: {e}"))?;
    let mut buf = Vec::new();
    resp.body_mut()
        .as_reader()
        .read_to_end(&mut buf)
        .map_err(|e| format!("Erro ao ler corpo HTTP: {e}"))?;
    Ok(buf)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn verify_sha256(bytes: &[u8], checksums_txt: &str, filename: &str) -> Result<(), String> {
    let expected = checksums_txt
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            if name == filename {
                Some(hash.to_lowercase())
            } else {
                None
            }
        })
        .ok_or_else(|| format!("Checksum SHA-256 para {filename} não encontrado"))?;

    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(format!(
            "SHA-256 inválido! Esperado {expected}, obtido {actual}"
        ));
    }
    Ok(())
}

fn download_verify_and_replace(
    download_url: &str,
    checksums_url: Option<&str>,
    sig_url: Option<&str>,
) -> Result<(), String> {
    let checksums_url = checksums_url.ok_or_else(|| {
        "Release sem SHA256SUMS.txt; atualização abortada por segurança".to_string()
    })?;
    let checksums_bytes = download_bytes(checksums_url)?;
    let checksums_txt = String::from_utf8_lossy(&checksums_bytes);

    let bin_bytes = download_bytes(download_url)?;
    verify_sha256(&bin_bytes, &checksums_txt, ASSET_NAME)?;

    if !MINISIGN_PUBKEY.is_empty() {
        let sig_url = sig_url
            .ok_or_else(|| "Release sem assinatura .minisig; atualização abortada".to_string())?;
        let sig_bytes = download_bytes(sig_url)?;
        let sig_str = String::from_utf8_lossy(&sig_bytes);
        let pk = minisign_verify::PublicKey::from_base64(MINISIGN_PUBKEY)
            .map_err(|e| format!("Chave pública minisign inválida: {e}"))?;
        let sig = minisign_verify::Signature::decode(&sig_str)
            .map_err(|e| format!("Assinatura minisign inválida: {e}"))?;
        pk.verify(&bin_bytes, &sig, false)
            .map_err(|e| format!("Falha na verificação criptográfica minisign: {e}"))?;
    }

    let tmp_path = std::env::temp_dir().join(format!("specscan-update-{}.exe", unix_now()));
    std::fs::write(&tmp_path, &bin_bytes)
        .map_err(|e| format!("Falha ao gravar binário temporário: {e}"))?;

    self_replace::self_replace(&tmp_path)
        .map_err(|e| format!("Falha ao substituir executável: {e}"))?;
    let _ = std::fs::remove_file(&tmp_path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_release_semver() {
        let release = GitHubRelease {
            tag_name: "v0.4.0".to_string(),
            assets: vec![
                GitHubAsset {
                    name: ASSET_NAME.to_string(),
                    browser_download_url: "https://example.com/app.exe".to_string(),
                },
                GitHubAsset {
                    name: CHECKSUMS_NAME.to_string(),
                    browser_download_url: "https://example.com/SHA256SUMS.txt".to_string(),
                },
            ],
        };
        assert!(matches!(
            evaluate_release(&release, "0.3.0"),
            UpdaterStatus::Available { .. }
        ));
        assert!(matches!(
            evaluate_release(&release, "0.4.0"),
            UpdaterStatus::UpToDate
        ));
        assert!(matches!(
            evaluate_release(&release, "0.5.0"),
            UpdaterStatus::UpToDate
        ));
    }

    #[test]
    fn test_verify_sha256() {
        let data = b"hello specscan";
        let hash = sha256_hex(data);
        let txt = format!("{hash}  {ASSET_NAME}\n");
        assert!(verify_sha256(data, &txt, ASSET_NAME).is_ok());
        assert!(verify_sha256(b"tampered", &txt, ASSET_NAME).is_err());
    }
}
