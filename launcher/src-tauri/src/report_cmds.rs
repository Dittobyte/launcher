// SPDX-License-Identifier: GPL-3.0-or-later
//! The commands behind the "Report a bug" window (report-dialog.js).

use serde::Serialize;
use std::collections::HashMap;
use tauri::AppHandle;

use crate::config::game_dir;
use crate::report::{self, Ask};
use crate::report_outbox::{self, Outcome};
use crate::{report_config, report_game};

/// Whether this build can send a report by itself.
#[tauri::command]
pub fn report_ready() -> bool {
    report_config::target().is_some()
}

#[derive(Serialize)]
pub struct Answer {
    /// "sent", "kept" (sent at a later try) or "refused" (save the logs and open the form instead).
    state: &'static str,
    number: Option<u64>,
}

/// Sends the player's line and the logs. `crash`: from the message after a crash.
#[tauri::command]
pub async fn send_report(app: AppHandle, text: String, crash: bool) -> Result<Answer, String> {
    let game = game_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let refused = Answer { state: "refused", number: None };
        let (Some(target), Some(outbox)) = (report_config::target(), report_game::outbox()) else { return Ok(refused) };
        let packed = report::make(&Ask { text, crash, ..Default::default() }, &game)?;
        Ok(match report_outbox::send(&target, &outbox, packed)? {
            Outcome::Sent(n) => Answer { state: "sent", number: Some(n) },
            Outcome::Kept => Answer { state: "kept", number: None },
            Outcome::Refused(_) => refused,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The texts the game shows, by key, in the player's language.
#[tauri::command]
pub fn set_report_texts(texts: HashMap<String, String>) -> Result<(), String> {
    if !report_ready() {
        return Ok(());
    }
    report_game::write_texts(&texts)
}
