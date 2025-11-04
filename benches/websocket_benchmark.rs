use criterion::{criterion_group, criterion_main, Criterion};
use openpaintboard_websocket::{ActorMessage};
use openpaintboard_storage::{MemoryStorage, Storage};
use std::sync::Arc;
use tokio::sync::mpsc;

// 基准测试Actor消息处理性能
fn bench_paint_request_handling(c: &mut Criterion) {
    c.bench_function("paint_request_handling", |b| {
        b.iter(|| {
            // 为每次迭代准备新的通道和数据
            let (actor_tx, _actor_rx) = mpsc::unbounded_channel();
            
            // 发送绘制请求
            let _ = actor_tx.send(ActorMessage::PaintRequest {
                x: 100,
                y: 200,
                r: 255,
                g: 128,
                b: 64,
                uid: 12345,
                token: uuid::Uuid::new_v4(),
                request_id: 999,
                client_id: uuid::Uuid::new_v4(),
            });
        });
    });
}

// 基准测试版面数据存储和检索性能
fn bench_board_storage_operations(c: &mut Criterion) {
    c.bench_function("board_storage_set_get", |b| {
        b.iter(|| {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let storage = Arc::new(MemoryStorage::new());
                let board_data = vec![255u8; 1000 * 600 * 3]; // 1000x600 RGB数据
                
                // 存储版面数据
                storage.set("board_data", board_data.clone()).await.unwrap();
                
                // 检索版面数据
                let _: Option<Vec<u8>> = storage.get("board_data").await.unwrap();
            });
        });
    });
}

// 基准测试包序列化性能
fn bench_packet_serialization(c: &mut Criterion) {
    use openpaintboard_protocol::Packet;
    
    c.bench_function("packet_serialization", |b| {
        b.iter(|| {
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
            
            let _ = packet.serialize().unwrap();
        });
    });
}

// 基准测试包反序列化性能
fn bench_packet_deserialization(c: &mut Criterion) {
    use openpaintboard_protocol::Packet;
    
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
    
    let serialized_data = packet.serialize().unwrap();
    
    c.bench_function("packet_deserialization", |b| {
        b.iter(|| {
            let _ = Packet::deserialize(&serialized_data).unwrap();
        });
    });
}

// 基准测试多个并发绘制请求的处理
fn bench_concurrent_paint_requests(c: &mut Criterion) {
    c.bench_function("concurrent_paint_requests", |b| {
        b.iter(|| {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                // 创建通道和多个测试数据
                let (actor_tx, _actor_rx) = mpsc::unbounded_channel();
                
                // 发送100个请求
                for i in 0..100 {
                    let _ = actor_tx.send(ActorMessage::PaintRequest {
                        x: (i % 1000) as u16,
                        y: (i / 1000) as u16,
                        r: (i % 256) as u8,
                        g: ((i * 2) % 256) as u8,
                        b: ((i * 3) % 256) as u8,
                        uid: i as u32,
                        token: uuid::Uuid::new_v4(),
                        request_id: i as u32,
                        client_id: uuid::Uuid::new_v4(),
                    });
                }
            });
        });
    });
}

criterion_group!(
    websocket_benches,
    bench_paint_request_handling,
    bench_board_storage_operations,
    bench_packet_serialization,
    bench_packet_deserialization,
    bench_concurrent_paint_requests
);
criterion_main!(websocket_benches);