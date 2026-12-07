//! The one-click updater: Tauri's own, its releases signed with our key (`tools/release/
//! make-updater-key.ps1`; the public half in `tauri.conf.json`) and looked for on the public
//! repository's GitHub releases. The app looks once as it starts, saying nothing unless it finds
//! one; Settings › General looks on a click. A new version is installed on the user's word: its
//! signature checked, Windows' installer run in its quiet way, the app closing for it.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

/// A new version found.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub version: String,
    /// What's new in it, as its release says.
    pub notes: Option<String>,
}

/// A newer version than this one, if the releases have one.
pub async fn check(app: &AppHandle) -> Result<Option<Found>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| Found { version: u.version.clone(), notes: u.body.clone() }))
}

/// The new version downloaded, its signature checked and installed; how much has come told to the
/// screens as it comes (`update-progress`: bytes, and the whole when known).
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("There's no new version to install.".into());
    };
    let progress = app.clone();
    let mut got = 0usize;
    update
        .download_and_install(
            move |chunk, total| {
                got += chunk;
                let _ = progress.emit("update-progress", (got, total));
            },
            || {},
        )
        .await
        .map_err(|e| format!("The new version couldn't be installed: {e}"))?;
    // on Windows the installer has taken over by now; anywhere else, start again
    app.restart();
}

#[cfg(test)]
mod tests {
    /// A release's update signature checked as the updater plugin checks it before installing: the
    /// signature over the file with the app's public key, then the version signed in its trusted
    /// comment against the one the release announces. `VPI_UPDATE_FILE=<a release's setup>
    /// VPI_UPDATE_VERSION=<its version> cargo test -p app an_update_signature_checked -- --ignored
    /// --nocapture`, its `.sig` beside it.
    #[test]
    #[ignore]
    fn an_update_signature_checked_as_the_updater_checks_it() {
        use base64::Engine;
        let file = std::path::PathBuf::from(std::env::var_os("VPI_UPDATE_FILE").expect("VPI_UPDATE_FILE"));
        let version = std::env::var("VPI_UPDATE_VERSION").expect("VPI_UPDATE_VERSION");
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let text = |b64: &str| String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64.trim()).unwrap()).unwrap();
        let public = minisign_verify::PublicKey::decode(&text(conf["plugins"]["updater"]["pubkey"].as_str().unwrap())).unwrap();
        let sig = file.with_file_name(format!("{}.sig", file.file_name().unwrap().to_string_lossy()));
        let signature = minisign_verify::Signature::decode(&text(&std::fs::read_to_string(sig).unwrap())).unwrap();
        public.verify(&std::fs::read(&file).unwrap(), &signature, true).unwrap();
        let signed = signature.trusted_comment().split('\t').find_map(|p| p.strip_prefix("version:"));
        println!("the signature holds; signed for {signed:?}, announced {version}");
        assert_eq!(signed, Some(version.as_str()));
    }
}
