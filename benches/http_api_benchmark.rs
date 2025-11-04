use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use openpaintboard_http::{create_router, AppState, routes};
use openpaintboard_storage::{MemoryStorage, Storage};
use std::sync::Arc;
use tokio::runtime::Runtime;
use axum::{
    body::Body,
    http::{Request, StatusCode, Method, Uri},
};
use serde_json::json;
use tower::ServiceExt; // for `call`, `oneshot`, and `ready`

// 基准测试获取版面数据的性能
fn bench_get_board(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    
    let board_storage = Arc::new(MemoryStorage::new());
    // 初始化版面数据
    let board_data = vec![255u8; 1000 * 600 * 3]; // 1000x600 RGB数据
    rt.block_on(async {
        board_storage.set("board_data", board_data).await.unwrap();
    });
    
    let app_state = AppState {
        board_storage,
    };
    
    let app = create_router(app_state);
    
    c.bench_function("get_board", |b| {
        b.to_async(&rt).iter(|| async {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri("/api/paintboard/getboard")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            
            assert_eq!(response.status(), StatusCode::OK);
        });
    });
}

// 基准测试获取Token的性能（成功情况）
fn bench_get_token_success(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    
    let board_storage = Arc::new(MemoryStorage::new());
    let app_state = AppState {
        board_storage,
    };
    
    let app = create_router(app_state);
    
    c.bench_function("get_token_success", |b| {
        b.to_async(&rt).iter(|| async {
            let request_body = serde_json::to_vec(&json!({
                "uid": 12345,
                "access_key": "valid_access_key_1234567890"
            })).unwrap();
            
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/auth/gettoken")
                        .header("content-type", "application/json")
                        .body(Body::from(request_body))
                        .unwrap(),
                )
                .await
                .unwrap();
            
            assert_eq!(response.status(), StatusCode::OK);
        });
    });
}

// 基准测试获取Token的性能（无效AccessKey情况）
fn bench_get_token_invalid_access_key(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    
    let board_storage = Arc::new(MemoryStorage::new());
    let app_state = AppState {
        board_storage,
    };
    
    let app = create_router(app_state);
    
    c.bench_function("get_token_invalid_access_key", |b| {
        b.to_async(&rt).iter(|| async {
            let request_body = serde_json::to_vec(&json!({
                "uid": 12345,
                "access_key": "short"
            })).unwrap();
            
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/auth/gettoken")
                        .header("content-type", "application/json")
                        .body(Body::from(request_body))
                        .unwrap(),
                )
                .await
                .unwrap();
            
            assert_eq!(response.status(), StatusCode::OK); // API返回200，但包含错误信息
        });
    });
}

// 对不同版面大小进行参数化基准测试
fn bench_get_board_parametrized(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    
    let sizes = vec![100, 500, 1000]; // 不同的宽度，高度固定为60
    
    let mut group = c.benchmark_group("get_board_parametrized");
    
    for size in sizes {
        let board_storage = Arc::new(MemoryStorage::new());
        // 初始化不同大小的版面数据
        let board_data = vec![255u8; size * 600 * 3];
        rt.block_on(async {
            board_storage.set("board_data", board_data).await.unwrap();
        });
        
        let app_state = AppState {
            board_storage,
        };
        
        let app = create_router(app_state);
        
        group.bench_function(BenchmarkId::from_parameter(size), |b| {
            b.to_async(&rt).iter(|| async {
                let response = app
                    .clone()
                    .oneshot(
                        Request::builder()
                            .method(Method::GET)
                            .uri("/api/paintboard/getboard")
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                
                assert_eq!(response.status(), StatusCode::OK);
            });
        });
    }
    
    group.finish();
}

criterion_group!(benches, bench_get_board, bench_get_token_success, bench_get_token_invalid_access_key, bench_get_board_parametrized);
criterion_main!(benches);