use crate::{
    models::{MfaAccount, MfaAccountInput},
    AppState,
};

#[tauri::command]
pub(crate) fn list_mfa_accounts(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<MfaAccount>, String> {
    state.store.list_mfa_accounts()
}

#[tauri::command]
pub(crate) fn create_mfa_account(
    state: tauri::State<'_, AppState>,
    input: MfaAccountInput,
) -> Result<MfaAccount, String> {
    state.store.create_mfa_account(input)
}

#[tauri::command]
pub(crate) fn update_mfa_account(
    state: tauri::State<'_, AppState>,
    id: String,
    input: MfaAccountInput,
) -> Result<MfaAccount, String> {
    state.store.update_mfa_account(id, input)
}

#[tauri::command]
pub(crate) fn delete_mfa_account(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state.store.delete_mfa_account(id)
}

#[tauri::command]
pub(crate) fn touch_mfa_account(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<MfaAccount, String> {
    state.store.touch_mfa_account(id)
}
