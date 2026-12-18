use super::{err, settings::write_setting, Store};
use chrono::{DateTime, Duration as ChronoDuration, SecondsFormat, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

const STAR_PROMPT_SETTING_KEY: &str = "github_star_prompt_state_v1";
const STAR_PROMPT_INITIAL_PASTE_COUNT: u64 = 5;
const STAR_PROMPT_FIRST_SNOOZE_DAYS: i64 = 7;
const STAR_PROMPT_FIRST_SNOOZE_PASTES: u64 = 30;
const STAR_PROMPT_SECOND_SNOOZE_DAYS: i64 = 30;
const STAR_PROMPT_SECOND_SNOOZE_PASTES: u64 = 100;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StarPromptStatus {
    #[default]
    Pending,
    Snoozed,
    Starred,
    Retired,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StarPromptState {
    status: StarPromptStatus,
    successful_paste_count: u64,
    snooze_count: u8,
    next_show_at: Option<String>,
    next_show_after_paste_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StarPromptSnapshot {
    status: StarPromptStatus,
    successful_paste_count: u64,
    snooze_count: u8,
    next_show_at: Option<String>,
    next_show_after_paste_count: Option<u64>,
    should_show: bool,
}

impl StarPromptState {
    fn is_terminal(&self) -> bool {
        matches!(
            self.status,
            StarPromptStatus::Starred | StarPromptStatus::Retired
        )
    }

    fn should_show_at(&self, current_time: DateTime<Utc>) -> bool {
        match self.status {
            StarPromptStatus::Pending => {
                self.successful_paste_count >= STAR_PROMPT_INITIAL_PASTE_COUNT
            }
            StarPromptStatus::Snoozed => {
                let has_enough_pastes = self
                    .next_show_after_paste_count
                    .is_some_and(|count| self.successful_paste_count >= count);
                let has_waited_long_enough = self.next_show_at.as_deref().is_some_and(|value| {
                    DateTime::parse_from_rfc3339(value)
                        .map(|date| current_time >= date.with_timezone(&Utc))
                        .unwrap_or(true)
                });
                has_enough_pastes && has_waited_long_enough
            }
            StarPromptStatus::Starred | StarPromptStatus::Retired => false,
        }
    }

    fn snapshot_at(&self, current_time: DateTime<Utc>) -> StarPromptSnapshot {
        StarPromptSnapshot {
            status: self.status,
            successful_paste_count: self.successful_paste_count,
            snooze_count: self.snooze_count,
            next_show_at: self.next_show_at.clone(),
            next_show_after_paste_count: self.next_show_after_paste_count,
            should_show: self.should_show_at(current_time),
        }
    }

    fn snooze_at(&mut self, current_time: DateTime<Utc>) {
        if self.is_terminal() {
            return;
        }

        self.snooze_count = self.snooze_count.saturating_add(1);
        match self.snooze_count {
            1 => {
                self.status = StarPromptStatus::Snoozed;
                self.next_show_at = Some(
                    (current_time + ChronoDuration::days(STAR_PROMPT_FIRST_SNOOZE_DAYS))
                        .to_rfc3339_opts(SecondsFormat::Secs, true),
                );
                self.next_show_after_paste_count = Some(
                    self.successful_paste_count
                        .saturating_add(STAR_PROMPT_FIRST_SNOOZE_PASTES),
                );
            }
            2 => {
                self.status = StarPromptStatus::Snoozed;
                self.next_show_at = Some(
                    (current_time + ChronoDuration::days(STAR_PROMPT_SECOND_SNOOZE_DAYS))
                        .to_rfc3339_opts(SecondsFormat::Secs, true),
                );
                self.next_show_after_paste_count = Some(
                    self.successful_paste_count
                        .saturating_add(STAR_PROMPT_SECOND_SNOOZE_PASTES),
                );
            }
            _ => {
                self.status = StarPromptStatus::Retired;
                self.next_show_at = None;
                self.next_show_after_paste_count = None;
            }
        }
    }

    fn mark_starred(&mut self) {
        self.status = StarPromptStatus::Starred;
        self.next_show_at = None;
        self.next_show_after_paste_count = None;
    }
}

impl Store {
    pub(crate) fn star_prompt_snapshot(&self) -> Result<StarPromptSnapshot, String> {
        let conn = self.connect()?;
        let state = self.star_prompt_state_with_conn(&conn)?;
        Ok(state.snapshot_at(Utc::now()))
    }

    pub(crate) fn record_successful_paste(&self) -> Result<StarPromptSnapshot, String> {
        let conn = self.connect()?;
        let mut state = self.star_prompt_state_with_conn(&conn)?;
        if !state.is_terminal() {
            state.successful_paste_count = state.successful_paste_count.saturating_add(1);
            self.write_star_prompt_state_with_conn(&conn, &state)?;
        }
        Ok(state.snapshot_at(Utc::now()))
    }

    pub(crate) fn snooze_star_prompt(&self) -> Result<StarPromptSnapshot, String> {
        let conn = self.connect()?;
        let mut state = self.star_prompt_state_with_conn(&conn)?;
        if state.is_terminal() {
            return Ok(state.snapshot_at(Utc::now()));
        }

        let current_time = Utc::now();
        state.snooze_at(current_time);
        self.write_star_prompt_state_with_conn(&conn, &state)?;
        Ok(state.snapshot_at(current_time))
    }

    pub(crate) fn mark_star_prompt_starred(&self) -> Result<StarPromptSnapshot, String> {
        let conn = self.connect()?;
        let mut state = self.star_prompt_state_with_conn(&conn)?;
        state.mark_starred();
        self.write_star_prompt_state_with_conn(&conn, &state)?;
        Ok(state.snapshot_at(Utc::now()))
    }

    fn star_prompt_state_with_conn(&self, conn: &Connection) -> Result<StarPromptState, String> {
        let Some(value) = self.setting_value_with_conn(conn, STAR_PROMPT_SETTING_KEY)? else {
            return Ok(StarPromptState::default());
        };

        Ok(serde_json::from_str(&value).unwrap_or_default())
    }

    fn write_star_prompt_state_with_conn(
        &self,
        conn: &Connection,
        state: &StarPromptState,
    ) -> Result<(), String> {
        let value = serde_json::to_string(state).map_err(err)?;
        write_setting(conn, STAR_PROMPT_SETTING_KEY, &value)
    }
}

#[cfg(test)]
mod star_prompt_tests {
    use super::*;

    fn test_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-08-08T08:00:00Z")
            .expect("valid test time")
            .with_timezone(&Utc)
    }

    #[test]
    fn first_prompt_requires_five_successful_pastes() {
        let current_time = test_time();
        let mut state = StarPromptState {
            successful_paste_count: 4,
            ..StarPromptState::default()
        };

        assert!(!state.should_show_at(current_time));
        state.successful_paste_count = 5;
        assert!(state.should_show_at(current_time));
    }

    #[test]
    fn snooze_requires_time_and_paste_thresholds_then_retires() {
        let current_time = test_time();
        let mut state = StarPromptState {
            successful_paste_count: 5,
            ..StarPromptState::default()
        };

        state.snooze_at(current_time);
        assert_eq!(state.status, StarPromptStatus::Snoozed);
        assert_eq!(state.next_show_after_paste_count, Some(35));
        state.successful_paste_count = 35;
        assert!(!state.should_show_at(current_time + ChronoDuration::days(6)));
        assert!(state.should_show_at(current_time + ChronoDuration::days(7)));

        state.snooze_at(current_time + ChronoDuration::days(7));
        assert_eq!(state.next_show_after_paste_count, Some(135));
        state.successful_paste_count = 135;
        assert!(!state.should_show_at(current_time + ChronoDuration::days(36)));
        assert!(state.should_show_at(current_time + ChronoDuration::days(37)));

        state.snooze_at(current_time + ChronoDuration::days(37));
        assert_eq!(state.status, StarPromptStatus::Retired);
        assert!(!state.should_show_at(current_time + ChronoDuration::days(365)));
    }

    #[test]
    fn starred_state_is_permanent() {
        let current_time = test_time();
        let mut state = StarPromptState {
            successful_paste_count: 5,
            ..StarPromptState::default()
        };

        state.mark_starred();
        assert_eq!(state.status, StarPromptStatus::Starred);
        assert!(!state.should_show_at(current_time));
        state.snooze_at(current_time);
        assert_eq!(state.status, StarPromptStatus::Starred);
    }
}
