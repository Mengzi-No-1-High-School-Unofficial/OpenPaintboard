use axum::{routing::get, Router};
use openpaintboard_http::{create_router as create_http_router, AppState};
use openpaintboard_websocket::{create_router as create_ws_router};
use openpaintboard_storage::{MemoryStorage, Storage};
use std::sync::Arc;
use tokio;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() {
    // 创建共享的存储实例
    let board_storage = Arc::new(MemoryStorage::new());
    
    // 初始化版面数据（1000x600像素，每个像素3字节RGB）
    let board_data = vec![255u8; 1000 * 600 * 3]; // 默认白色版面
    if let Err(e) = board_storage.set("board_data", board_data).await {
        eprintln!("Failed to initialize board data: {}", e);
    }
    
    // 创建Actor通道
    let (actor_tx, actor_rx) = mpsc::unbounded_channel();
    
    // 创建应用状态
    let app_state = AppState {
        board_storage: board_storage.clone(),
    };
    
    // 启动PaintActor
    let actor = openpaintboard_websocket::PaintActor::new(
        board_storage.clone(),
        actor_rx
    );
    tokio::spawn(async move {
        actor.run().await;
    });
    
    // 创建HTTP路由器
    let http_router = create_http_router(app_state);
    
    // 创建WebSocket路由器
    let ws_router = create_ws_router(actor_tx);
    
    // 合并路由器
    let app = http_router.merge(ws_router);
    
    // 启动服务器
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Server running on http://0.0.0:3000");
    
    axum::serve(listener, app)
        .await
        .unwrap();
}
