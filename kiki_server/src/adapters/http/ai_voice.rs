use std::sync::Arc;

use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::core::domain::ai_voice::{EntrySource, LearningEventType, PreferredLanguage};
use crate::core::errors::DomainError;
use crate::core::use_cases::{
    AiVoiceRecommendationUseCase, AiVoiceSessionUseCase, CreateAiVoiceSessionCommand,
    SubmitAiVoiceEventCommand,
};
use crate::shared::api_response::ApiResponse;
use crate::utils::jwt::JwtUtils;

#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    pub scene_id: String,
    pub entry: EntrySource,
    #[serde(default = "default_language")]
    pub preferred_language: PreferredLanguage,
}

#[derive(Debug, Deserialize)]
pub struct SubmitEventRequest {
    pub action_id: String,
    pub event_type: LearningEventType,
    pub item_id: Option<String>,
    #[serde(default)]
    pub hint_count: u32,
    pub client_occurred_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct FinishSessionRequest {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct RecommendationQuery {
    pub exclude_scene_id: Option<String>,
    pub preferred_language: Option<PreferredLanguage>,
}

fn default_language() -> PreferredLanguage {
    PreferredLanguage::Bilingual
}

pub async fn recommendation_handler(
    State(use_case): State<Arc<AiVoiceRecommendationUseCase>>,
    headers: HeaderMap,
    Query(query): Query<RecommendationQuery>,
) -> Response {
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let _language = query
        .preferred_language
        .unwrap_or(PreferredLanguage::Bilingual);
    if !ai_voice_enabled() {
        return success(
            json!({
                "enabled": false,
                "scene": null,
                "reason": "AI Voice 功能暂未开放",
                "greeting_text": "",
                "greeting_audio_url": null,
                "mode": "disabled",
            }),
            "AI Voice 未启用",
        );
    }
    match use_case
        .execute(&user_id, query.exclude_scene_id.as_deref())
        .await
    {
        Ok(result) => success(
            json!({
                "enabled": result.enabled,
                "scene": result.scene,
                "reason": result.reason,
                "greeting_text": result.greeting_text,
                "greeting_audio_url": result.greeting_audio_url,
                "mode": result.mode,
            }),
            "获取推荐成功",
        ),
        Err(_) => success(
            json!({
                "enabled": true,
                "scene": null,
                "reason": "推荐暂时不可用",
                "greeting_text": "嗨，我是 Kiki！你可以自己选一张喜欢的卡片。",
                "greeting_audio_url": null,
                "mode": "rules",
            }),
            "已使用降级推荐",
        ),
    }
}

fn ai_voice_enabled() -> bool {
    std::env::var("KIKI_AI_VOICE_ENABLED")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        })
        .unwrap_or(false)
}

pub async fn create_session_handler(
    State(use_case): State<Arc<AiVoiceSessionUseCase>>,
    headers: HeaderMap,
    Json(request): Json<CreateSessionRequest>,
) -> Response {
    if !ai_voice_enabled() {
        return error(StatusCode::NOT_FOUND, 201, "AI Voice 功能暂未开放");
    }
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let key = match idempotency_key(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    match use_case
        .create_session(CreateAiVoiceSessionCommand {
            user_id,
            idempotency_key: key,
            scene_id: request.scene_id,
            entry_source: request.entry,
            preferred_language: request.preferred_language,
        })
        .await
    {
        Ok(session) => success(
            json!({
                "session_id": session.id,
                "status": session.status,
                "scene_id": session.scene_id,
                "action": session.current_action,
                "expires_at": session.expires_at,
            }),
            "会话创建成功",
        ),
        Err(error) => domain_error(error),
    }
}

pub async fn get_session_handler(
    State(use_case): State<Arc<AiVoiceSessionUseCase>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !ai_voice_enabled() {
        return error(StatusCode::NOT_FOUND, 201, "AI Voice 功能暂未开放");
    }
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    match use_case.get_session(&user_id, &session_id).await {
        Ok(session) => success(
            json!({
                "session_id": session.id,
                "status": session.status,
                "scene_id": session.scene_id,
                "action": session.current_action,
                "progress": {"mastery_score": null},
                "expires_at": session.expires_at,
            }),
            "获取成功",
        ),
        Err(error) => domain_error(error),
    }
}

pub async fn submit_event_handler(
    State(use_case): State<Arc<AiVoiceSessionUseCase>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(request): Json<SubmitEventRequest>,
) -> Response {
    if !ai_voice_enabled() {
        return error(StatusCode::NOT_FOUND, 201, "AI Voice 功能暂未开放");
    }
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let key = match idempotency_key(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    match use_case
        .submit_event(SubmitAiVoiceEventCommand {
            user_id,
            session_id,
            idempotency_key: key,
            action_id: request.action_id,
            event_type: request.event_type,
            item_id: request.item_id,
            hint_count: request.hint_count,
            client_occurred_at: request.client_occurred_at,
            consume_voice_call: false,
            consume_model_call: false,
        })
        .await
    {
        Ok(result) => success(json!(result), "事件已接收"),
        Err(error) => domain_error(error),
    }
}

pub async fn submit_voice_handler(
    State(use_case): State<Arc<AiVoiceSessionUseCase>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Response {
    if !ai_voice_enabled() {
        return error(StatusCode::NOT_FOUND, 201, "AI Voice 功能暂未开放");
    }
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let key = match idempotency_key(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let mut audio = None;
    let mut audio_content_type = None;
    let mut action_id = None;
    let mut duration_ms = None;
    let mut format = None;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return error(StatusCode::BAD_REQUEST, 100, "无法读取语音表单"),
        };
        let name = field.name().unwrap_or_default().to_owned();
        let content_type = field.content_type().map(str::to_owned);
        match name.as_str() {
            "audio" => match field.bytes().await {
                Ok(bytes) if !bytes.is_empty() && bytes.len() <= 2 * 1024 * 1024 => {
                    audio = Some(bytes);
                    audio_content_type = content_type;
                }
                Ok(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, 102, "录音不能超过 2 MB"),
                Err(_) => return error(StatusCode::BAD_REQUEST, 100, "无法读取录音"),
            },
            "action_id" => action_id = field.text().await.ok(),
            "duration_ms" => {
                duration_ms = field.text().await.ok().and_then(|value| value.parse().ok())
            }
            "format" => format = field.text().await.ok(),
            _ => {}
        }
    }
    let Some(audio) = audio else {
        return error(StatusCode::BAD_REQUEST, 101, "缺少录音文件");
    };
    let Some(action_id) = action_id.filter(|value| !value.trim().is_empty()) else {
        return error(StatusCode::BAD_REQUEST, 101, "缺少 action_id");
    };
    let Some(duration_ms) = duration_ms else {
        return error(StatusCode::BAD_REQUEST, 101, "缺少 duration_ms");
    };
    let mime_type = match format.as_deref() {
        Some("wav") => "audio/wav",
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("ogg") => "audio/ogg",
        Some(_) => return error(StatusCode::BAD_REQUEST, 102, "不支持的录音格式"),
        None => audio_content_type.as_deref().unwrap_or(""),
    };
    match use_case
        .submit_voice(
            user_id,
            session_id,
            key,
            action_id,
            &audio,
            mime_type,
            duration_ms,
        )
        .await
    {
        Ok(result) => success(json!(result), "语音回答已处理"),
        Err(error) => domain_error(error),
    }
}

pub async fn finish_session_handler(
    State(use_case): State<Arc<AiVoiceSessionUseCase>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(request): Json<FinishSessionRequest>,
) -> Response {
    if !ai_voice_enabled() {
        return error(StatusCode::NOT_FOUND, 201, "AI Voice 功能暂未开放");
    }
    let user_id = match user_id(&headers) {
        Ok(value) => value,
        Err(response) => return response,
    };
    if let Err(response) = idempotency_key(&headers) {
        return response;
    }
    let completed = request.reason == "completed";
    if !matches!(
        request.reason.as_str(),
        "completed" | "user_exit" | "app_background" | "timeout"
    ) {
        return error(StatusCode::BAD_REQUEST, 100, "无效的结束原因");
    }
    match use_case
        .finish_session(&user_id, &session_id, completed)
        .await
    {
        Ok(result) => success(
            json!({
                "status": result.status,
                "summary": result.summary,
                "stars": result.stars,
                "next_recommendation": null,
                "closing_text": result.closing_text,
                "closing_audio_url": result.closing_audio_url,
            }),
            "会话已结束",
        ),
        Err(error) => domain_error(error),
    }
}

fn user_id(headers: &HeaderMap) -> std::result::Result<String, Response> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, 202, "缺少认证令牌"))?;
    JwtUtils::verify_token(token)
        .map(|claims| claims.sub)
        .map_err(|_| error(StatusCode::UNAUTHORIZED, 202, "无效的认证令牌"))
}

fn idempotency_key(headers: &HeaderMap) -> std::result::Result<String, Response> {
    headers
        .get("Idempotency-Key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 128)
        .map(str::to_owned)
        .ok_or_else(|| error(StatusCode::BAD_REQUEST, 101, "缺少有效的 Idempotency-Key"))
}

fn success(data: Value, message: &str) -> Response {
    (StatusCode::OK, Json(ApiResponse::success(data, message))).into_response()
}

fn error(status: StatusCode, code: u32, message: &str) -> Response {
    (status, Json(ApiResponse::<Value>::error(code, message))).into_response()
}

fn domain_error(error_value: DomainError) -> Response {
    match error_value {
        DomainError::NotFound(message) => error(StatusCode::NOT_FOUND, 201, &message),
        DomainError::Validation(message) => error(StatusCode::UNPROCESSABLE_ENTITY, 103, &message),
        DomainError::InvalidState(message) => error(StatusCode::CONFLICT, 300, &message),
        DomainError::Authentication(message) => error(StatusCode::UNAUTHORIZED, 202, &message),
        DomainError::PermissionDenied(message) | DomainError::Authorization(message) => {
            error(StatusCode::FORBIDDEN, 301, &message)
        }
        _ => error(StatusCode::INTERNAL_SERVER_ERROR, 500, "服务暂时不可用"),
    }
}
