//! Explicit log retrieval. Only a fixed vocabulary and counts may leave the viewer.
use super::*;
use nexus_engine::Support;

#[derive(Serialize)]
pub(super) struct LogView {
    text: String,
    summary: String,
    retrieved: u64,
    version: String,
}

fn summary(text: &str) -> String {
    let mut out = format!("Receiver log • {} lines", text.lines().count());
    for word in [
        "error",
        "warning",
        "warn",
        "info",
        "install",
        "is_exists",
        "get_task_progress",
        "stop",
        "get",
        "post",
    ] {
        let count = text
            .lines()
            .filter(|line| {
                line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .any(|part| part.eq_ignore_ascii_case(word))
            })
            .count();
        if count > 0 {
            out.push_str(&format!("\n{word} • {count}"));
        }
    }
    out
}

fn supported(model: &Model) -> Option<(Settings, String)> {
    let (settings, _) = model.verified.as_ref()?;
    let detection = model.detection.as_ref()?;
    if !settings.same_receiver(&model.prefs.settings)
        || settings.profile != Profile::Rawblue
        || detection.profile != settings.profile
        || detection.capabilities.receiver_log != Support::Confirmed
    {
        return None;
    }
    Some((settings.clone(), detection.version.clone()?))
}

#[tauri::command]
pub(super) async fn receiver_logs(state: State<'_, Shared>) -> Result<Option<LogView>> {
    inventory::yield_to_user(&state).await;
    let (settings, version, generation) = {
        let mut s = state.lock().unwrap();
        let Some((settings, version)) = supported(&s) else {
            return Ok(None);
        };
        s.begin_receiver_check()?;
        (settings, version, s.inventory.generation())
    };
    let result = async {
        let receiver = settings.receiver(None)?;
        let log = receiver.receiver_log().await?;
        let text = log.as_untrusted_text();
        Ok(Some(LogView {
            text: text.to_owned(),
            summary: summary(text),
            retrieved: timestamp(),
            version,
        }))
    }
    .await;
    let mut s = state.lock().unwrap();
    s.testing = false;
    if s.inventory.generation() != generation || supported(&s).is_none() {
        return Ok(None);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_uses_aggregate_labels_only() {
        let raw = r"INFO GET http://10.0.0.1:123/a/secret/key.pkg?token=private
[Error] C:\users\alice\game.pkg /home/alice/other.pkg
POST /api/is_exists Authorization: Bearer password
<script>alert(1)</script>";
        assert_eq!(
            summary(raw),
            "Receiver log • 4 lines\nerror • 1\ninfo • 1\nis_exists • 1\nget • 1\npost • 1"
        );
    }
    #[test]
    fn requires_matching_confirmed_capability_even_on_default_port() {
        let mut s = Model::default();
        s.verified = Some((s.prefs.settings.clone(), 1));
        s.detection = Some(Detection {
            profile: Profile::Rawblue,
            version: Some("3.58".into()),
            capabilities: nexus_engine::Capabilities {
                title_lookup: Support::Confirmed,
                status: Support::Confirmed,
                receiver_log: Support::Unverified,
                pause_resume: Support::Unverified,
            },
        });
        assert!(supported(&s).is_none());
        s.detection.as_mut().unwrap().capabilities.receiver_log = Support::Confirmed;
        assert!(supported(&s).is_some());
        s.prefs.settings.profile = Profile::Classic;
        s.verified = Some((s.prefs.settings.clone(), 1));
        s.detection.as_mut().unwrap().profile = Profile::Classic;
        assert!(supported(&s).is_none());
    }
}
