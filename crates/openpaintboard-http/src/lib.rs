use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use openpaintboard_protocol::{
    BoardData, DataResponse, GetTokenRequest, TokenResponse, 
    TokenErrorType
};
use openpaintboard_storage::{MemoryStorage, Storage};

// 全局状态结构
#[derive(Clone)]
pub struct AppState {
    pub board_storage: Arc<MemoryStorage>,
}

// API路由模块
pub mod routes {
    use super::*;

    // 获取版面 - GET /api/paintboard/getboard
    pub async fn get_board(State(state): State<AppState>) -> impl IntoResponse {
        // 从存储中获取版面数据
        // 这里需要从存储中获取完整的版面数据（1000x600像素的RGB数据）
        // 版面数据格式：每个像素3字节（R, G, B），总共 1000 * 600 * 3 = 1,800,000 字节
        match state.board_storage.get::<Vec<u8>>("board_data").await {
            Ok(Some(board_data)) => {
                // 返回二进制数据
                (StatusCode::OK, board_data).into_response()
            }
            Ok(None) => {
                // 如果没有版面数据，返回默认的空白版面
                let default_board_data = vec![255u8; 1000 * 600 * 3]; // 默认白色版面
                (StatusCode::OK, default_board_data).into_response()
            }
            Err(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "Failed to get board data").into_response()
            }
        }
    }

    // 获取Token - POST /api/auth/gettoken
    pub async fn get_token(
        State(state): State<AppState>,
        Json(payload): Json<GetTokenRequest>,
    ) -> impl IntoResponse {
        // 验证请求参数
        if payload.uid == 0 || payload.access_key.is_empty() {
            let error_response: DataResponse<TokenResponse> = DataResponse {
                data: None,
                error: Some("Invalid request parameters".to_string()),
            };
            return (StatusCode::BAD_REQUEST, Json(error_response)).into_response();
        }

        // 这里需要实现Token验证逻辑
        // 1. 验证access_key是否有效
        // 2. 验证uid是否与access_key匹配
        // 3. 生成Token并返回
        
        // 在实际实现中，这里需要连接到验证服务
        // 目前我们使用模拟的验证逻辑
        let token_response = validate_access_key(&state, payload.uid, &payload.access_key).await;

        let response = DataResponse {
            data: Some(token_response),
            error: None,
        };

        (StatusCode::OK, Json(response)).into_response()
    }
}

// 验证AccessKey的辅助函数
async fn validate_access_key(
    state: &AppState,
    uid: u32,
    access_key: &str,
) -> TokenResponse {
    // 这里应该实现实际的验证逻辑
    // 1. 检查access_key是否有效
    // 2. 检查uid是否与access_key匹配
    
    // 模拟验证逻辑
    // 在实际部署中，这应该连接到外部验证服务或数据库
    if access_key.len() < 10 {
        return TokenResponse {
            token: None,
            error_type: Some(TokenErrorType::InvalidAccessKey),
        };
    }
    
    // 模拟UID匹配检查
    // 在实际部署中，这应该检查access_key是否确实属于指定的uid
    if uid == 0 {
        return TokenResponse {
            token: None,
            error_type: Some(TokenErrorType::UidMismatch),
        };
    }
    
    // 如果验证成功，生成一个新的Token
    TokenResponse {
        token: Some(uuid::Uuid::new_v4().to_string()),
        error_type: None,
    }
}

// 创建HTTP应用路由器
pub fn create_router(state: AppState) -> Router {
    Router::new()
        // 获取版面路由
        .route("/api/paintboard/getboard", get(routes::get_board))
        // 获取Token路由
        .route("/api/auth/gettoken", post(routes::get_token))
        // 添加CORS中间件
        .layer(CorsLayer::permissive())
        // 添加应用状态
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::{Request, StatusCode}};
    use serde_json::json;
    use tower::ServiceExt; // for `app.oneshot()`

    #[tokio::test]
    async fn test_get_token() {
        let board_storage = Arc::new(MemoryStorage::new());
        let state = AppState { board_storage };
        let app = create_router(state);

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/gettoken")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "uid": 12345,
                            "access_key": "valid_access_key"
                        })).unwrap()
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}