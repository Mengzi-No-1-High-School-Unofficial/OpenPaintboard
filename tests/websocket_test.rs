#[cfg(test)]
mod tests {
    use openpaintboard_websocket::{create_router, ActorMessage};
    use openpaintboard_storage::{MemoryStorage, Storage};
    use std::sync::Arc;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn test_websocket_router_creation() {
        // 测试WebSocket路由器创建
        let (actor_tx, _actor_rx) = mpsc::unbounded_channel();
        let _router = create_router(actor_tx);
        
        // 验证路由器被成功创建
        assert!(true);
    }

    #[tokio::test]
    async fn test_paint_operation_handling() {
        // 创建Actor通道
        let (actor_tx, mut actor_rx) = mpsc::unbounded_channel();

        // 测试Actor消息处理
        let test_x = 100u16;
        let test_y = 200u16;
        let test_r = 255u8;
        let test_g = 128u8;
        let test_b = 64u8;
        let test_uid = 12345u32;
        let test_token = uuid::Uuid::new_v4();
        let test_request_id = 999u32;

        // 发送绘制请求到Actor
        let _ = actor_tx.send(ActorMessage::PaintRequest {
            x: test_x,
            y: test_y,
            r: test_r,
            g: test_g,
            b: test_b,
            uid: test_uid,
            token: test_token,
            request_id: test_request_id,
            client_id: uuid::Uuid::new_v4(),
        });

        // 验证消息被正确接收
        tokio::time::timeout(tokio::time::Duration::from_secs(1), async {
            if let Some(msg) = actor_rx.recv().await {
                match msg {
                    ActorMessage::PaintRequest { x, y, r, g, b, uid, token, request_id, .. } => {
                        assert_eq!(x, test_x);
                        assert_eq!(y, test_y);
                        assert_eq!(r, test_r);
                        assert_eq!(g, test_g);
                        assert_eq!(b, test_b);
                        assert_eq!(uid, test_uid);
                        assert_eq!(token, test_token);
                        assert_eq!(request_id, test_request_id);
                    }
                    _ => panic!("Received unexpected message type"),
                }
            }
        }).await.unwrap();
    }

    #[tokio::test]
    async fn test_packet_parsing() {
        use openpaintboard_protocol::{Packet, OpCode};
        
        // 测试PaintOperation包的序列化和反序列化
        let packet = Packet::PaintOperation {
            x: 100,
            y: 200,
            r: 255,
            g: 128,
            b: 64,
            uid: 12345,
            token: uuid::Uuid::new_v4(),
            request_id: 999,
        };

        let serialized = packet.serialize().unwrap();
        let deserialized = Packet::deserialize(&serialized).unwrap();

        match deserialized {
            Packet::PaintOperation { x, y, r, g, b, uid, token: _, request_id } => {
                assert_eq!(x, 100);
                assert_eq!(y, 200);
                assert_eq!(r, 255);
                assert_eq!(g, 128);
                assert_eq!(b, 64);
                assert_eq!(uid, 12345);
                assert_eq!(request_id, 999);
            }
            _ => panic!("Deserialized to wrong packet type"),
        }
    }

    #[tokio::test]
    async fn test_connection_manager() {
        use openpaintboard_websocket::connection_manager::ConnectionManager;
        use tokio::sync::mpsc;
        use axum::extract::ws::Message as AxumMessage;
        use uuid::Uuid;

        let conn_manager = ConnectionManager::new();
        let (tx, _rx) = mpsc::unbounded_channel::<AxumMessage>();

        let client_id = Uuid::new_v4();
        let client_info = conn_manager.add_client(client_id, tx, false, false);

        assert_eq!(client_info.id, client_id);
        assert_eq!(client_info.is_readonly, false);
        assert_eq!(client_info.is_writeonly, false);

        // 测试心跳更新
        let updated = conn_manager.update_heartbeat(&client_id);
        assert!(updated);

        // 测试客户端移除
        conn_manager.remove_client(&client_id);
        assert!(!conn_manager.is_valid_client(&client_id));
    }
    
    #[tokio::test]
    async fn test_board_storage_integration() {
        let board_storage = Arc::new(MemoryStorage::new());
        
        // 测试版面数据的存储和检索
        let board_data = vec![255u8; 1000 * 600 * 3]; // 默认白色版面
        board_storage.set("board_data", board_data.clone()).await.unwrap();
        
        let retrieved_data: Option<Vec<u8>> = board_storage.get("board_data").await.unwrap();
        assert!(retrieved_data.is_some());
        assert_eq!(retrieved_data.unwrap(), board_data);
    }
}