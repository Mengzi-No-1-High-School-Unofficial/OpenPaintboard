pub mod connection_manager;

use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::{RwLock, mpsc, broadcast};
use tokio::time::{Duration, Instant};
use dashmap::DashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use axum::extract::ws::Message;
use axum::extract::ws::WebSocket as AxumWebSocket;
use openpaintboard_protocol::{Packet, OpCode, PaintStatusCode, PacketParser, BoardData, Color};
use openpaintboard_storage::{Storage, MemoryStorage};
use crate::connection_manager::{ConnectionManager, ClientInfo};

// Actor消息类型
#[derive(Debug, Clone)]
pub enum ActorMessage {
    // 来自WebSocket连接的绘制请求
    PaintRequest {
        x: u16,
        y: u16,
        r: u8,
        g: u8,
        b: u8,
        uid: u32,
        token: Uuid,
        request_id: u32,
        client_id: Uuid,
    },
    // 广播绘制消息给所有连接
    BroadcastPaint {
        x: u16,
        y: u16,
        r: u8,
        g: u8,
        b: u8,
    },
    // 客户端连接
    ClientConnected {
        client_id: Uuid,
        ws_sender: mpsc::UnboundedSender<Message>,
        readonly: bool,
        writeonly: bool,
    },
    // 客户端断开连接
    ClientDisconnected {
        client_id: Uuid,
    },
    // 发送消息给特定客户端
    SendMessage {
        client_id: Uuid,
        message: Message,
    },
    // 心跳请求
    Heartbeat {
        client_id: Uuid,
    },
}

// PaintActor - 单线程处理版面更新的Actor
pub struct PaintActor {
    board_storage: Arc<MemoryStorage>,
    connection_manager: Arc<ConnectionManager>,
    broadcast_tx: broadcast::Sender<Vec<u8>>,
    rx: mpsc::UnboundedReceiver<ActorMessage>,
    last_paint_time: HashMap<(u16, u16), Instant>, // 记录每个坐标点的最后绘制时间
    cooldown_duration: Duration, // 冷却时间
}

impl PaintActor {
    pub fn new(
        board_storage: Arc<MemoryStorage>,
        rx: mpsc::UnboundedReceiver<ActorMessage>,
    ) -> Self {
        let connection_manager = Arc::new(ConnectionManager::new());
        
        Self {
            board_storage,
            connection_manager,
            broadcast_tx: broadcast::channel(10).0,
            rx,
            last_paint_time: HashMap::new(),
            cooldown_duration: Duration::from_secs(1), // 1秒冷却时间
        }
    }

    pub async fn run(mut self) {
        while let Some(message) = self.rx.recv().await {
            match message {
                ActorMessage::PaintRequest {
                    x,
                    y,
                    r,
                    g,
                    b,
                    uid,
                    token,
                    request_id,
                    client_id,
                } => {
                    self.handle_paint_request(x, y, r, g, b, uid, token, request_id, client_id).await;
                }
                ActorMessage::BroadcastPaint { x, y, r, g, b } => {
                    self.broadcast_paint_message(x, y, r, g, b).await;
                }
                ActorMessage::ClientConnected {
                    client_id,
                    ws_sender,
                    readonly,
                    writeonly,
                } => {
                    self.handle_client_connected(client_id, ws_sender, readonly, writeonly).await;
                }
                ActorMessage::ClientDisconnected { client_id } => {
                    self.handle_client_disconnected(client_id).await;
                }
                ActorMessage::SendMessage { client_id, message } => {
                    self.send_message_to_client(client_id, message).await;
                }
                ActorMessage::Heartbeat { client_id } => {
                    self.handle_heartbeat(client_id).await;
                }
            }
        }
    }

    async fn handle_paint_request(
        &mut self,
        x: u16,
        y: u16,
        r: u8,
        g: u8,
        b: u8,
        uid: u32,
        token: Uuid,
        request_id: u32,
        client_id: Uuid,
    ) {
        // 验证Token是否有效
        if !self.validate_token(uid, token).await {
            self.send_paint_result_to_client(client_id, request_id, PaintStatusCode::InvalidToken).await;
            return;
        }

        // 检查冷却时间
        if self.is_on_cooldown(x, y) {
            self.send_paint_result_to_client(client_id, request_id, PaintStatusCode::Cooling).await;
            return;
        }

        // 检查坐标是否有效
        if x >= 1000 || y >= 600 {
            self.send_paint_result_to_client(client_id, request_id, PaintStatusCode::InvalidFormat).await;
            return;
        }

        // 更新版面数据
        if let Err(_) = self.update_board_pixel(x, y, r, g, b).await {
            self.send_paint_result_to_client(client_id, request_id, PaintStatusCode::ServerError).await;
            return;
        }

        // 记录绘制时间以实现冷却
        self.last_paint_time.insert((x, y), Instant::now());

        // 广播绘制消息
        self.broadcast_paint_message(x, y, r, g, b).await;

        // 发送成功结果
        self.send_paint_result_to_client(client_id, request_id, PaintStatusCode::Success).await;
    }

    async fn validate_token(&self, uid: u32, token: Uuid) -> bool {
        // 这里应该连接到Token验证服务
        // 暂时实现简单的验证逻辑
        // 在实际部署中，这应该检查token是否与uid匹配，并且是否有效
        token.as_u128() != 0 // 简单的验证，实际实现需要连接验证服务
    }

    fn is_on_cooldown(&self, x: u16, y: u16) -> bool {
        if let Some(last_time) = self.last_paint_time.get(&(x, y)) {
            last_time.elapsed() < self.cooldown_duration
        } else {
            false
        }
    }

    async fn update_board_pixel(&mut self, x: u16, y: u16, r: u8, g: u8, b: u8) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // 获取当前版面数据
        let mut board_data: Vec<u8> = self.board_storage.get("board_data").await
            .unwrap_or_else(|_| None)
            .unwrap_or_else(|| vec![255u8; 1000 * 600 * 3]); // 默认白色版面

        // 验证坐标
        if x >= 1000 || y >= 600 {
            return Err("Invalid coordinates".into());
        }

        // 计算像素在数据中的位置 (RGB格式)
        let index = (y as usize) * 1000 * 3 + (x as usize) * 3;
        if index + 2 >= board_data.len() {
            return Err("Index out of bounds".into());
        }

        // 更新像素颜色
        board_data[index] = r;
        board_data[index + 1] = g;
        board_data[index + 2] = b;

        // 保存更新后的版面数据
        self.board_storage.set("board_data", board_data).await
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;

        Ok(())
    }

    async fn broadcast_paint_message(&self, x: u16, y: u16, r: u8, g: u8, b: u8) {
        // 创建PaintMessage数据包
        let packet = Packet::PaintMessage { x, y, r, g, b };
        if let Ok(data) = packet.serialize() {
            // 通过广播通道发送给所有监听者
            let _ = self.broadcast_tx.send(data);
        }
    }

    async fn send_paint_result_to_client(&self, client_id: Uuid, request_id: u32, status_code: PaintStatusCode) {
        // 创建PaintResult数据包
        let packet = Packet::PaintResult {
            id: request_id,
            status_code: status_code as u8
        };
        
        if let Ok(data) = packet.serialize() {
            // 发送PaintResult到指定客户端
            self.connection_manager.send_to_client(&client_id, Message::Binary(data));
        }
    }
    
    async fn send_paint_result(&self, request_id: u32, status_code: PaintStatusCode) {
        // 创建PaintResult数据包
        let packet = Packet::PaintResult {
            id: request_id,
            status_code: status_code as u8
        };
        
        if let Ok(data) = packet.serialize() {
            // 发送PaintResult到广播通道，这样发起请求的客户端也能收到结果
            // 在实际实现中，可能需要更精确的定向发送机制
            let _ = self.broadcast_tx.send(data);
        }
    }

    async fn handle_client_connected(
        &mut self,
        client_id: Uuid,
        ws_sender: mpsc::UnboundedSender<Message>,
        readonly: bool,
        writeonly: bool,
    ) {
        // 使用连接管理器添加客户端
        self.connection_manager.add_client(client_id, ws_sender, readonly, writeonly);
        
        // 订阅广播消息
        let mut broadcast_rx = self.broadcast_tx.subscribe();
        let client_id_clone = client_id;
        let connection_manager = self.connection_manager.clone();
        
        // 启动广播监听任务
        tokio::spawn(async move {
            while let Ok(data) = broadcast_rx.recv().await {
                if !connection_manager.send_to_client(&client_id_clone, Message::Binary(data)) {
                    break; // 客户端断开连接
                }
            }
        });
    }

    async fn handle_client_disconnected(&mut self, client_id: Uuid) {
        self.connection_manager.remove_client(&client_id);
    }

    async fn send_message_to_client(&self, client_id: Uuid, message: Message) {
        self.connection_manager.send_to_client(&client_id, message);
    }

    async fn handle_heartbeat(&mut self, client_id: Uuid) {
        self.connection_manager.update_heartbeat(&client_id);
    }
}

// WebSocket连接处理器
pub struct WebSocketHandler {
    actor_tx: mpsc::UnboundedSender<ActorMessage>,
    client_id: Uuid,
    parser: PacketParser,
    readonly: bool,
    writeonly: bool,
}

impl WebSocketHandler {
    pub fn new(actor_tx: mpsc::UnboundedSender<ActorMessage>, readonly: bool, writeonly: bool) -> Self {
        Self {
            actor_tx,
            client_id: Uuid::new_v4(),
            parser: PacketParser::new(),
            readonly,
            writeonly,
        }
    }

    pub async fn handle_connection(&mut self, ws: AxumWebSocket) {
        let (mut ws_tx, mut ws_rx) = ws.split();
        
        // 创建消息发送器
        let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
        
        // 发送连接消息到Actor
        let _ = self.actor_tx.send(ActorMessage::ClientConnected {
            client_id: self.client_id,
            ws_sender: tx,
            readonly: self.readonly,
            writeonly: self.writeonly,
        });

        // 处理消息发送任务
        let actor_tx_for_sender = self.actor_tx.clone();
        let client_id = self.client_id;
        tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                if ws_tx.send(message).await.is_err() {
                    // 发送失败，客户端可能已断开
                    let _ = actor_tx_for_sender.send(ActorMessage::ClientDisconnected { client_id });
                    break;
                }
            }
        });

        // 处理接收消息任务
        while let Some(result) = ws_rx.next().await {
            match result {
                Ok(msg) => {
                    // 即使处理消息出错，也继续处理其他消息
                    let _ = self.handle_message(msg).await;
                }
                Err(_) => {
                    break; // 连接错误，必须断开
                }
            }
        }

        // 连接断开，通知Actor
        let _ = self.actor_tx.send(ActorMessage::ClientDisconnected {
            client_id: self.client_id,
        });
    }

    async fn handle_message(&mut self, msg: Message) -> Result<(), ()> {
        match msg {
            Message::Text(_) => {
                // WebSocket API使用二进制协议，不处理文本消息
                // 发送错误信息给客户端而不是关闭连接
                Ok(())
            }
            Message::Binary(data) => {
                // 使用粘包解析器处理数据
                self.parser.append_data(&data);
                
                match self.parser.parse_packets() {
                    Ok(packets) => {
                        for packet in packets {
                            // 即使处理单个包出错，也不应终止整个连接
                            if let Err(_) = self.handle_packet(packet).await {
                                // 可以选择记录错误但保持连接
                            }
                        }
                        Ok(())
                    }
                    Err(_) => {
                        // 解析错误，向客户端发送错误信息而不是关闭连接
                        // 在实际实现中，可以发送特定的错误包
                        Ok(())
                    }
                }
            }
            Message::Ping(_) => {
                // Axum自动处理ping/pong
                Ok(())
            }
            Message::Pong(_) => {
                // Axum自动处理ping/pong
                Ok(())
            }
            Message::Close(_) => {
                // 连接关闭
                Err(())
            }
        }
    }

    async fn handle_packet(&mut self, packet: Packet) -> Result<(), ()> {
        match packet {
            Packet::PaintOperation { x, y, r, g, b, uid, token, request_id } => {
                // 检查是否为只读模式
                if self.readonly {
                    // 只读客户端不能发送绘制操作
                    // 发送错误结果给客户端而不是关闭连接
                    let error_result = Packet::PaintResult {
                        id: request_id,
                        status_code: PaintStatusCode::NoPermission as u8,
                    };
                    
                    if let Ok(data) = error_result.serialize() {
                        let _ = self.actor_tx.send(ActorMessage::SendMessage {
                            client_id: self.client_id,
                            message: Message::Binary(data),
                        });
                    }
                    return Ok(());
                }
                
                // 发送绘制请求到Actor
                let _ = self.actor_tx.send(ActorMessage::PaintRequest {
                    x,
                    y,
                    r,
                    g,
                    b,
                    uid,
                    token,
                    request_id,
                    client_id: self.client_id,
                });
                
                Ok(())
            }
            Packet::ClientHeartbeat => {
                // 客户端心跳响应，可以通知Actor更新心跳时间
                let _ = self.actor_tx.send(ActorMessage::Heartbeat {
                    client_id: self.client_id,
                });
                
                Ok(())
            }
            Packet::PaintMessage { .. } => {
                // 客户端不应该发送PaintMessage，这是服务端到客户端的
                // 发送警告信息给客户端而不是关闭连接
                Ok(())
            }
            Packet::PaintResult { .. } => {
                // 客户端不应该发送PaintResult，这是服务端到客户端的
                // 发送警告信息给客户端而不是关闭连接
                Ok(())
            }
            Packet::ServerHeartbeat => {
                // 客户端不应该发送ServerHeartbeat，这是服务端到客户端的
                // 发送警告信息给客户端而不是关闭连接
                Ok(())
            }
        }
    }
}

// 创建WebSocket路由器
use axum::{
    extract::{
        ws::{WebSocketUpgrade, WebSocket},
        Query,
    },
    response::Response,
    Router,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct WsQuery {
    readonly: Option<String>,
    writeonly: Option<String>,
}

pub fn create_router(actor_tx: mpsc::UnboundedSender<ActorMessage>) -> Router {
    Router::new()
        .route("/api/paintboard/ws", axum::routing::get(ws_handler))
        .with_state(actor_tx)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    axum::extract::State(actor_tx): axum::extract::State<mpsc::UnboundedSender<ActorMessage>>,
) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, actor_tx, query))
}

async fn handle_socket(
    socket: AxumWebSocket,
    actor_tx: mpsc::UnboundedSender<ActorMessage>,
    query: WsQuery,
) {
    let readonly = query.readonly.as_deref() == Some("1") || query.readonly.as_deref() == Some("true");
    let writeonly = query.writeonly.as_deref() == Some("1") || query.writeonly.as_deref() == Some("true");
    
    let mut handler = WebSocketHandler::new(actor_tx, readonly, writeonly);
    handler.handle_connection(socket).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio;

    #[tokio::test]
    async fn test_paint_actor_creation() {
        let board_storage = Arc::new(MemoryStorage::new());
        let (tx, rx) = mpsc::unbounded_channel();
        
        let actor = PaintActor::new(board_storage, rx);
        // Actor创建成功，没有panic
        assert!(true);
    }
}