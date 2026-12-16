use amm_runtime::{linked, project::Project};
use anyhow::Result;
use std::path::Path;

pub fn open(path: &Path) -> Result<Project> {
    linked::open_path(path, |hint, names| {
        let message = format!(
            "필요한 악기 모음을 연결해 주세요.\n\n{hint}\n\n{}",
            names.join("\n")
        );
        let answer = rfd::MessageDialog::new()
            .set_title("악기 모음 연결")
            .set_description(message)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        let title = match answer {
            rfd::MessageDialogResult::Yes => format!("악기 모음 연결 · {hint}"),
            // rfd returns Cancel when a Linux sandbox lacks the message-dialog helper.
            // The file portal still works and can display the requested instruments.
            #[cfg(target_os = "linux")]
            rfd::MessageDialogResult::Cancel => {
                format!("AMI 연결 · {hint} · {}", names.join(", "))
            }
            _ => return Ok(None),
        };
        Ok(rfd::FileDialog::new()
            .set_title(title)
            .add_filter("악기 모음", &["ami"])
            .pick_file())
    })
}
