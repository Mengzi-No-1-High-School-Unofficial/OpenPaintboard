use openpaintboard_protocol::{Packet, Color, BoardData, PacketParser};
use uuid::Uuid;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

// 测试PaintOperation包的序列化性能
fn bench_paint_operation_serialize(c: &mut Criterion) {
    let packet = Packet::PaintOperation {
        x: 500,
        y: 300,
        r: 255,
        g: 128,
        b: 64,
        uid: 12345,
        token: Uuid::new_v4(),
        request_id: 999,
    };

    c.bench_function("paint_operation_serialize", |b| {
        b.iter(|| {
            let _ = black_box(&packet).serialize().unwrap();
        })
    });
}

// 测试PaintOperation包的反序列化性能
fn bench_paint_operation_deserialize(c: &mut Criterion) {
    let packet = Packet::PaintOperation {
        x: 500,
        y: 300,
        r: 255,
        g: 128,
        b: 64,
        uid: 12345,
        token: Uuid::new_v4(),
        request_id: 999,
    };
    let serialized = packet.serialize().unwrap();

    c.bench_function("paint_operation_deserialize", |b| {
        b.iter(|| {
            let _ = Packet::deserialize(black_box(&serialized)).unwrap();
        })
    });
}

// 测试PaintMessage包的序列化性能
fn bench_paint_message_serialize(c: &mut Criterion) {
    let packet = Packet::PaintMessage {
        x: 500,
        y: 300,
        r: 255,
        g: 128,
        b: 64,
    };

    c.bench_function("paint_message_serialize", |b| {
        b.iter(|| {
            let _ = black_box(&packet).serialize().unwrap();
        })
    });
}

// 测试PaintMessage包的反序列化性能
fn bench_paint_message_deserialize(c: &mut Criterion) {
    let packet = Packet::PaintMessage {
        x: 500,
        y: 300,
        r: 255,
        g: 128,
        b: 64,
    };
    let serialized = packet.serialize().unwrap();

    c.bench_function("paint_message_deserialize", |b| {
        b.iter(|| {
            let _ = Packet::deserialize(black_box(&serialized)).unwrap();
        })
    });
}

// 测试获取颜色性能
fn bench_get_color_at(c: &mut Criterion) {
    let mut board_data = vec![0u8; 1000 * 600 * 3]; // 600*1000*3 bytes for RGB data
    for i in 0..board_data.len() {
        board_data[i] = (i % 256) as u8;
    }
    let board = BoardData::from_bytes(board_data);

    c.bench_function("get_color_at", |b| {
        b.iter(|| {
            let _ = black_box(&board).get_color_at(500, 300);
        })
    });
}

// 测试Color结构体的字符串化性能
fn bench_color_to_string(c: &mut Criterion) {
    let color = Color { r: 255, g: 128, b: 64 };

    c.bench_function("color_to_string", |b| {
        b.iter(|| {
            let _ = format!("{}", black_box(&color));
        })
    });
}

// 测试大量包的解析性能
fn bench_packet_parser(c: &mut Criterion) {
    let mut data = Vec::new();
    
    // 创建多个PaintMessage包
    for i in 0..100 {
        let packet = Packet::PaintMessage {
            x: (i * 10) as u16,
            y: (i * 5) as u16,
            r: (i % 256) as u8,
            g: ((i * 2) % 256) as u8,
            b: ((i * 3) % 256) as u8,
        };
        data.extend(packet.serialize().unwrap());
    }
    
    c.bench_function("packet_parser", |b| {
        b.iter(|| {
            let mut parser = PacketParser::new();
            parser.append_data(black_box(&data));
            let _ = parser.parse_packets();
        })
    });
}

criterion_group!(
    protocol_benchmarks,
    bench_paint_operation_serialize,
    bench_paint_operation_deserialize,
    bench_paint_message_serialize,
    bench_paint_message_deserialize,
    bench_get_color_at,
    bench_color_to_string,
    bench_packet_parser
);

criterion_main!(protocol_benchmarks);