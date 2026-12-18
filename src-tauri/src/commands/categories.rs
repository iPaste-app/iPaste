use crate::{
    models::{Category, CategoryItem, CategoryWithItem},
    AppState,
};

#[tauri::command]
pub(crate) fn list_categories(state: tauri::State<'_, AppState>) -> Result<Vec<Category>, String> {
    state.store.list_categories()
}

#[tauri::command]
pub(crate) fn list_category_items(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<CategoryItem>, String> {
    state.store.list_category_items()
}

#[tauri::command]
pub(crate) fn reorder_categories(
    state: tauri::State<'_, AppState>,
    category_ids: Vec<String>,
) -> Result<Vec<Category>, String> {
    state.store.reorder_categories(category_ids)
}

#[tauri::command]
pub(crate) fn reorder_category_items(
    state: tauri::State<'_, AppState>,
    category_id: String,
    item_ids: Vec<String>,
) -> Result<Vec<CategoryItem>, String> {
    state.store.reorder_category_items(category_id, item_ids)
}

#[tauri::command]
pub(crate) fn create_category(
    state: tauri::State<'_, AppState>,
    name: String,
    color: String,
) -> Result<Category, String> {
    state.store.create_category(name, color)
}

#[tauri::command]
pub(crate) fn create_category_with_clip(
    state: tauri::State<'_, AppState>,
    name: String,
    color: String,
    clip_id: String,
    source_collection: Option<String>,
) -> Result<CategoryWithItem, String> {
    state.store.create_category_from(
        name,
        color,
        clip_id,
        source_collection.as_deref() == Some("category"),
    )
}

#[tauri::command]
pub(crate) fn update_category(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    color: String,
) -> Result<Category, String> {
    state.store.update_category(id, name, color)
}

#[tauri::command]
pub(crate) fn delete_category(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.store.delete_category(id)
}

#[tauri::command]
pub(crate) fn add_clip_to_category(
    state: tauri::State<'_, AppState>,
    clip_id: String,
    category_id: String,
    source_collection: Option<String>,
) -> Result<CategoryItem, String> {
    state.store.add_to_category_from(
        clip_id,
        category_id,
        source_collection.as_deref() == Some("category"),
    )
}

#[tauri::command]
pub(crate) fn remove_category_item(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state.store.remove_category_item(id)
}
