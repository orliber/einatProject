//! Writing style (D-043).

use crate::*;

#[tauri::command]
pub(crate) async fn style_overview(state: tauri::State<'_, AppState>) -> Res<StyleOverview> {
    with_core(&state, |c| c.style_overview()).await
}

/// A past report: the bytes arrive as the raw request body, the file name as a header.
#[tauri::command]
pub(crate) async fn import_style_source(
    state: tauri::State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Res<StyleImportPreview> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(internal("body"));
    };
    let file_name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .unwrap_or_default();
    let bytes = bytes.clone();
    off_lock(
        &state,
        move |c| c.begin_import_style_source(&file_name, bytes),
        |job| job.run(),
        |c, read| c.finish_import_style_source(read),
    )
    .await
}

#[tauri::command]
pub(crate) async fn save_style_source(
    state: tauri::State<'_, AppState>,
    token: String,
    included: Vec<u32>,
    title: Option<String>,
) -> Res<StyleSourceView> {
    with_core(&state, move |c| {
        c.save_style_source(&token, &included, title.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn discard_style_upload(state: tauri::State<'_, AppState>) -> Res<()> {
    with_core(&state, |c| {
        c.discard_style_upload();
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_style_source(state: tauri::State<'_, AppState>, id: String) -> Res<()> {
    with_core(&state, move |c| c.delete_style_source(&id)).await
}

#[tauri::command]
pub(crate) async fn prepare_style_analysis(
    state: tauri::State<'_, AppState>,
    source_id: String,
) -> Res<Prepared> {
    with_core(&state, move |c| c.prepare_style_analysis(&source_id)).await
}

#[tauri::command]
pub(crate) async fn send_style_analysis(
    state: tauri::State<'_, AppState>,
    approval_id: String,
) -> Res<StyleAnalysisResult> {
    let id = approval_id.clone();
    let out = with_core(&state, move |c| {
        c.begin_send(&id, dv_core::SendKind::StyleAnalysis)
    })
    .await?;
    let (out, response) = transmit(&state, approval_id, out).await?;
    with_core(&state, move |c| c.finish_style_analysis(out, response)).await
}

#[tauri::command]
pub(crate) async fn prepare_style_profile(state: tauri::State<'_, AppState>) -> Res<Prepared> {
    with_core(&state, |c| c.prepare_style_profile()).await
}

#[tauri::command]
pub(crate) async fn send_style_profile(
    state: tauri::State<'_, AppState>,
    approval_id: String,
) -> Res<StyleProfileView> {
    let id = approval_id.clone();
    let out = with_core(&state, move |c| {
        c.begin_send(&id, dv_core::SendKind::StyleSynthesis)
    })
    .await?;
    let (out, response) = transmit(&state, approval_id, out).await?;
    with_core(&state, move |c| c.finish_style_profile(out, response)).await
}

#[tauri::command]
pub(crate) async fn save_style_draft(
    state: tauri::State<'_, AppState>,
    profile: dv_core::StyleProfile,
) -> Res<StyleProfileView> {
    with_core(&state, move |c| c.save_style_draft(profile)).await
}

/// Her change to the profile in use, in use at once (D-234).
#[tauri::command]
pub(crate) async fn apply_style_profile(
    state: tauri::State<'_, AppState>,
    profile: dv_core::StyleProfile,
) -> Res<StyleProfileView> {
    with_core(&state, move |c| c.apply_style_profile(profile)).await
}

/// What a drafting request is told about her style for one section (D-234). Local only.
#[tauri::command]
pub(crate) async fn style_section_preview(
    state: tauri::State<'_, AppState>,
    section_key: String,
) -> Res<dv_core::StyleSectionPreview> {
    with_core(&state, move |c| c.style_section_preview(&section_key)).await
}

#[tauri::command]
pub(crate) async fn approve_style_draft(
    state: tauri::State<'_, AppState>,
) -> Res<StyleProfileView> {
    with_core(&state, |c| c.approve_style_draft()).await
}

#[tauri::command]
pub(crate) async fn discard_style_draft(state: tauri::State<'_, AppState>) -> Res<()> {
    with_core(&state, |c| c.discard_style_draft()).await
}

#[tauri::command]
pub(crate) async fn restore_style_version(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Res<StyleProfileView> {
    with_core(&state, move |c| c.restore_style_version(&id)).await
}

#[tauri::command]
pub(crate) async fn set_style_enabled(state: tauri::State<'_, AppState>, on: bool) -> Res<()> {
    with_core(&state, move |c| c.set_style_enabled(on)).await
}

#[tauri::command]
pub(crate) async fn forget_style_learning(state: tauri::State<'_, AppState>) -> Res<()> {
    with_core(&state, |c| c.forget_style_learning()).await
}

#[tauri::command]
pub(crate) async fn reset_style(state: tauri::State<'_, AppState>) -> Res<()> {
    with_core(&state, |c| c.reset_style()).await
}

#[tauri::command]
pub(crate) async fn accept_style_suggestion(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Res<StyleProfileView> {
    with_core(&state, move |c| c.accept_style_suggestion(&id)).await
}

#[tauri::command]
pub(crate) async fn dismiss_style_suggestion(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Res<()> {
    with_core(&state, move |c| c.dismiss_style_suggestion(&id)).await
}

#[tauri::command]
pub(crate) async fn prepare_interpretations(state: tauri::State<'_, AppState>) -> Res<Prepared> {
    with_core(&state, |c| c.prepare_interpretations()).await
}

#[tauri::command]
pub(crate) async fn send_interpretations(
    state: tauri::State<'_, AppState>,
    approval_id: String,
) -> Res<InterpretationResult> {
    let id = approval_id.clone();
    let out = with_core(&state, move |c| {
        c.begin_send(&id, dv_core::SendKind::Interpretation)
    })
    .await?;
    let (out, response) = transmit(&state, approval_id, out).await?;
    with_core(&state, move |c| c.finish_interpretations(out, response)).await
}

#[tauri::command]
pub(crate) async fn update_interpretation(
    state: tauri::State<'_, AppState>,
    id: String,
    text: Option<String>,
    approved: Option<bool>,
    enabled: Option<bool>,
) -> Res<InterpretationView> {
    with_core(&state, move |c| {
        c.update_interpretation(&id, text, approved, enabled)
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_interpretation(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Res<()> {
    with_core(&state, move |c| c.delete_interpretation(&id)).await
}
