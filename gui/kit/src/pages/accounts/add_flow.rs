//! 添加账号的表单状态与常量。

use crate::pages::accounts::types::{AgentRow, LoginStart};

pub const FORM_NEED_CALLBACK: &str = "accountsPage.needCallback";
pub const FORM_NEED_TOKEN: &str = "accountsPage.needToken";
pub const FORM_NEED_API_KEY: &str = "accountsPage.needApiKey";

pub fn is_form_error(message: Option<&str>) -> bool {
    matches!(message, Some(m) if m == FORM_NEED_CALLBACK || m == FORM_NEED_TOKEN || m == FORM_NEED_API_KEY)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddStep {
    #[default]
    OAuth,
    Token,
    Local,
}

impl AddStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OAuth => "oauth",
            Self::Token => "token",
            Self::Local => "local",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddBusy {
    Start,
    Callback,
    Finish,
    Import,
    Token,
}

impl AddBusy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Callback => "callback",
            Self::Finish => "finish",
            Self::Import => "import",
            Self::Token => "token",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AddDialogState {
    pub generation: u64,
    pub agent: Option<String>,
    pub step: AddStep,
    pub login: Option<LoginStart>,
    pub callback: String,
    pub token: String,
    pub oauth_mode: String,
    pub idc_region: String,
    pub idc_start_url: String,
    pub error: Option<String>,
    pub busy: Option<AddBusy>,
    pub copied: bool,
    pub copied_code: bool,
    pub copy_revision: u64,
}

impl AddDialogState {
    pub fn is_open(&self) -> bool {
        self.agent.is_some()
    }

    pub fn open(&mut self, agent: Option<&str>) {
        self.generation = self.generation.wrapping_add(1);
        self.agent = agent.map(str::to_string);
        self.step = AddStep::OAuth;
        self.login = None;
        self.callback.clear();
        self.token.clear();
        self.oauth_mode.clear();
        self.idc_region.clear();
        self.idc_start_url.clear();
        self.error = None;
        self.busy = None;
        self.clear_copy();
    }

    pub(super) fn clear_copy(&mut self) {
        self.copy_revision = self.copy_revision.wrapping_add(1);
        self.copied = false;
        self.copied_code = false;
    }

    pub fn close(&mut self) {
        self.open(None);
    }

    pub fn select_step(&mut self, step: AddStep) {
        if self.step != step {
            self.generation = self.generation.wrapping_add(1);
            self.busy = None;
            self.login = None;
            self.callback.clear();
        }
        self.step = step;
    }
}

pub fn supports_oauth_for(agent: Option<&AgentRow>) -> bool {
    match agent {
        Some(row) => row.supports_oauth != Some(false),
        None => true,
    }
}

pub fn supports_api_key_for(agent: Option<&AgentRow>) -> bool {
    agent.is_some_and(|row| row.supports_api_key == Some(true))
}

pub fn default_tab_for(agent: Option<&AgentRow>) -> AddStep {
    if supports_oauth_for(agent) {
        AddStep::OAuth
    } else {
        AddStep::Local
    }
}

pub fn default_oauth_mode_for(agent: Option<&AgentRow>) -> String {
    agent
        .and_then(|row| row.oauth_modes.as_ref())
        .and_then(|modes| modes.first())
        .map(|mode| mode.id.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_error_keys_and_defaults() {
        assert!(is_form_error(Some(FORM_NEED_CALLBACK)));
        assert!(is_form_error(Some(FORM_NEED_API_KEY)));
        assert!(!is_form_error(Some("accountsPage.other")));
        assert!(!is_form_error(None));
        let mut state = AddDialogState::default();
        assert!(!state.is_open());
        state.open(Some("codex"));
        assert!(state.is_open());
        assert_eq!(state.step, AddStep::OAuth);
        state.select_step(AddStep::Token);
        state.close();
        assert!(!state.is_open());
        assert_eq!(state.step, AddStep::OAuth);
    }

    #[test]
    fn supports_flags_and_tabs() {
        let row = AgentRow {
            id: "x".into(),
            display_name: "X".into(),
            supports_oauth: Some(false),
            supports_api_key: Some(true),
            ..Default::default()
        };
        assert!(!supports_oauth_for(Some(&row)));
        assert!(supports_api_key_for(Some(&row)));
        assert_eq!(default_tab_for(Some(&row)), AddStep::Local);
        assert_eq!(default_tab_for(None), AddStep::OAuth);
    }
}
