use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::{mpsc, RwLock};
use tokio::time::{Duration, Instant};
use dashmap::DashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use axum::extract::ws::Message;
use openpaintboard_protocol::{Packet, PaintStatusCode};

// 客户端连接信息
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub id: Uuid,
    pub uid: Option<u32>,
    pub token: Option<Uuid>,
    pub connected_at: DateTime<Utc>,
    pub last_heartbeat: Instant,
    pub is_readonly: bool,
    pub is_writeonly: bool,
    pub request_map: Arc<RwLock<HashMap<u32, Uuid>>>, // request_id 到 client_id 的映射
}

// 连接管理器
pub struct ConnectionManager {
    clients: Arc<DashMap<Uuid, ClientInfo>>,
    client_senders: Arc<DashMap<Uuid, mpsc::UnboundedSender<Message>>>,
    heartbeat_interval: Duration,
    max_connections_per_ip: usize,
}

impl ConnectionManager {
    pub fn new() -> Self {
        Self {
            clients: Arc::new(DashMap::new()),
            client_senders: Arc::new(DashMap::new()),
            heartbeat_interval: Duration::from_secs(30), // 30秒心跳间隔
            max_connections_per_ip: 3, // 每个IP最多3个读写连接
        }
    }

    pub fn add_client(
        &self,
        client_id: Uuid,
        sender: mpsc::UnboundedSender<Message>,
        readonly: bool,
        writeonly: bool,
    ) -> ClientInfo {
        let client_info = ClientInfo {
            id: client_id,
            uid: None,
            token: None,
            connected_at: Utc::now(),
            last_heartbeat: Instant::now(),
            is_readonly: readonly,
            is_writeonly: writeonly,
            request_map: Arc::new(RwLock::new(HashMap::new())),
        };

        self.clients.insert(client_id, client_info.clone());
        self.client_senders.insert(client_id, sender);

        client_info
    }

    pub fn remove_client(&self, client_id: &Uuid) {
        self.clients.remove(client_id);
        self.client_senders.remove(client_id);
    }

    pub fn update_client_token(&self, client_id: &Uuid, uid: u32, token: Uuid) -> bool {
        if let Some(mut client) = self.clients.get_mut(client_id) {
            client.uid = Some(uid);
            client.token = Some(token);
            true
        } else {
            false
        }
    }

    pub fn update_heartbeat(&self, client_id: &Uuid) -> bool {
        if let Some(mut client) = self.clients.get_mut(client_id) {
            client.last_heartbeat = Instant::now();
            true
        } else {
            false
        }
    }

    pub fn is_valid_client(&self, client_id: &Uuid) -> bool {
        self.clients.contains_key(client_id)
    }

    pub fn get_client(&self, client_id: &Uuid) -> Option<ClientInfo> {
        self.clients.get(client_id).map(|c| c.clone())
    }

    pub fn get_client_sender(&self, client_id: &Uuid) -> Option<mpsc::UnboundedSender<Message>> {
        self.client_senders.get(client_id).map(|sender| sender.clone())
    }

    pub fn broadcast_to_all(&self, message: Message) {
        for entry in self.client_senders.iter() {
            let _ = entry.send(message.clone());
        }
    }

    pub fn send_to_client(&self, client_id: &Uuid, message: Message) -> bool {
        if let Some(sender) = self.client_senders.get(client_id) {
            sender.send(message).is_ok()
        } else {
            false
        }
    }
    
    pub fn broadcast_to_client(&self, client_id: &Uuid, message: Message) -> bool {
        self.send_to_client(client_id, message)
    }

    pub fn get_client_count(&self) -> usize {
        self.clients.len()
    }

    pub fn get_readonly_client_count(&self) -> usize {
        self.clients
            .iter()
            .filter(|client| client.is_readonly)
            .count()
    }

    pub fn get_writeonly_client_count(&self) -> usize {
        self.clients
            .iter()
            .filter(|client| client.is_writeonly)
            .count()
    }

    pub fn get_readwrite_client_count(&self) -> usize {
        self.clients
            .iter()
            .filter(|client| !client.is_readonly && !client.is_writeonly)
            .count()
    }

    pub fn check_connection_limits(&self, readonly: bool, writeonly: bool) -> Result<(), String> {
        if readonly {
            // 只读连接限制为50个
            if self.get_readonly_client_count() >= 50 {
                return Err("Too many readonly connections".to_string());
            }
        } else if writeonly {
            // 只写连接限制为5个
            if self.get_writeonly_client_count() >= 5 {
                return Err("Too many writeonly connections".to_string());
            }
        } else {
            // 读写连接限制为3个
            if self.get_readwrite_client_count() >= 3 {
                return Err("Too many readwrite connections".to_string());
            }
        }
        
        Ok(())
    }

    pub fn cleanup_stale_connections(&self) {
        let now = Instant::now();
        let heartbeat_timeout = Duration::from_secs(60); // 60秒无心跳则超时
        
        let stale_clients: Vec<Uuid> = self.clients
            .iter()
            .filter(|client| now.duration_since(client.last_heartbeat) > heartbeat_timeout)
            .map(|client| client.id)
            .collect();
        
        for client_id in stale_clients {
            self.remove_client(&client_id);
        }
    }
}

impl Default for ConnectionManager {
    fn default() -> Self {
        Self::new()
    }
}