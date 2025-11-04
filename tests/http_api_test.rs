#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use openpaintboard_http::{create_router, AppState};
    use openpaintboard_storage::{MemoryStorage, Storage};
    use serde_json::json;
    use std::sync::Arc;
    use tokio;
    use tower::ServiceExt; // for `app.oneshot()`
    use bytes::Bytes;

    #[tokio::test]
    async fn test_get_board() {
        let board_storage = Arc::new(MemoryStorage::new());
        
        // 初始化版面数据
        let board_data = vec![255u8; 1000 * 600 * 3]; // 默认白色版面
        board_storage.set("board_data", board_data).await.unwrap();
        
        let state = AppState { board_storage };
        let app = create_router(state);

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/paintboard/getboard")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        
        // 检查响应体大小是否正确（1000*600*3字节）
        let body_bytes: Bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body_bytes.len(), 1000 * 600 * 3);
    }

    #[tokio::test]
    async fn test_get_token_success() {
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
                            "access_key": "valid_access_key_1234567890"  // 模拟有效的access_key
                        })).unwrap()
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        
        // 检查响应内容
        let body_bytes: Bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let response_str = String::from_utf8(body_bytes.to_vec()).unwrap();
        let response_json: serde_json::Value = serde_json::from_str(&response_str).unwrap();
        
        // 检查是否包含data字段
        assert!(response_json.get("data").is_some());
        
        // 检查token是否成功生成
        if let Some(token_data) = response_json["data"].as_object() {
            assert!(token_data.get("token").is_some());
            assert!(token_data.get("error_type").is_some());
            assert!(token_data["token"].is_string());
            assert!(token_data["token"].as_str().unwrap().len() > 0);
        }
    }

    #[tokio::test]
    async fn test_get_token_invalid_access_key() {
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
                            "access_key": "short" // 无效的access_key
                        })).unwrap()
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK); // API返回200 OK，但data中包含错误信息
        
        // 检查响应内容
        let body_bytes: Bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let response_str = String::from_utf8(body_bytes.to_vec()).unwrap();
        let response_json: serde_json::Value = serde_json::from_str(&response_str).unwrap();
        
        // 检查是否包含data字段
        assert!(response_json.get("data").is_some());
        
        // 检查错误类型
        if let Some(token_data) = response_json["data"].as_object() {
            assert!(token_data.get("token").is_some());
            assert!(token_data.get("error_type").is_some());
            
            // 对于无效的access_key，应该返回InvalidAccessKey错误
            assert_eq!(token_data["error_type"], "INVALID_ACCESS_KEY");
            assert!(token_data["token"].is_null());
        }
    }

    #[tokio::test]
    async fn test_get_token_bad_request() {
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
                            "uid": 0,  // 无效的uid
                            "access_key": ""  // 无效的access_key
                        })).unwrap()
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}