use axum::{routing::get, Router};
use openpaintboard_http::{create_router, AppState};
use openpaintboard_storage::{MemoryStorage, Storage};
use std::sync::Arc;
use tokio;

#[tokio::main]
async fn main() {
    // 创建共享的存储实例
    let board_storage = Arc::new(MemoryStorage::new());
    
    // 初始化版面数据（1000x600像素，每个像素3字节RGB）
    let board_data = vec![255u8; 1000 * 600 * 3]; // 默认白色版面
    if let Err(e) = board_storage.set("board_data", board_data).await {
        eprintln!("Failed to initialize board data: {}", e);
    }
    
    // 创建应用状态
    let app_state = AppState {
        board_storage,
    };
    
    // 创建HTTP路由器
    let http_router = create_router(app_state);
    
    // 启动服务器
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Server running on http://0.0.0.0:3000");
    
    axum::serve(listener, http_router)
        .await
        .unwrap();
}
