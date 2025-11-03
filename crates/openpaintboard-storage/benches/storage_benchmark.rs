use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use openpaintboard_storage::{MemoryStorage, Storage};
use tokio::runtime::Runtime;

fn bench_set_operation(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let storage = MemoryStorage::new();
    
    c.bench_function("memory_storage_set", |b| {
        b.iter(|| {
            rt.block_on(async {
                storage.set(black_box("key"), black_box("value")).await.unwrap();
            })
        })
    });
}

fn bench_get_operation(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let storage = MemoryStorage::new();
    
    // 预先设置一个值
    rt.block_on(async {
        storage.set("key", "value").await.unwrap();
    });
    
    c.bench_function("memory_storage_get", |b| {
        b.iter(|| {
            rt.block_on(async {
                let _: Option<String> = storage.get(black_box("key")).await.unwrap();
            })
        })
    });
}

fn bench_set_complex_data(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let storage = MemoryStorage::new();
    
    #[derive(serde::Serialize, serde::Deserialize, Clone)]
    struct ComplexData {
        id: u32,
        name: String,
        values: Vec<u32>,
        metadata: std::collections::HashMap<String, String>,
    }
    
    let data = ComplexData {
        id: 12345,
        name: "test_item".to_string(),
        values: (0..100).collect(),
        metadata: {
            let mut map = std::collections::HashMap::new();
            for i in 0..10 {
                map.insert(format!("key_{}", i), format!("value_{}", i));
            }
            map
        },
    };
    
    c.bench_function("memory_storage_set_complex", |b| {
        b.iter(|| {
            rt.block_on(async {
                storage.set(black_box("complex_key"), black_box(data.clone())).await.unwrap();
            })
        })
    });
}

fn bench_multiple_operations(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let storage = MemoryStorage::new();
    
    c.bench_function("memory_storage_multiple_ops", |b| {
        b.iter(|| {
            rt.block_on(async {
                // 执行一系列操作
                storage.set(black_box("key1"), black_box("value1")).await.unwrap();
                storage.set(black_box("key2"), black_box("value2")).await.unwrap();
                let _: Option<String> = storage.get(black_box("key1")).await.unwrap();
                storage.delete(black_box("key2")).await.unwrap();
            })
        })
    });
}

fn bench_with_different_sizes(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let storage = MemoryStorage::new();
    
    let mut group = c.benchmark_group("memory_storage_set_different_sizes");
    
    for size in [10, 100, 1000, 10000] {
        let data = "x".repeat(size);
        let key = format!("key_{}", size);
        
        group.bench_with_input(
            BenchmarkId::from_parameter(size),
            &(key.clone(), data.clone()),
            |b, (key, data)| {
                b.iter(|| {
                    rt.block_on(async {
                        storage.set(black_box(key.as_str()), black_box(data.clone())).await.unwrap();
                    })
                })
            },
        );
    }
    
    group.finish();
}

criterion_group!(
    benches,
    bench_set_operation,
    bench_get_operation,
    bench_set_complex_data,
    bench_multiple_operations,
    bench_with_different_sizes
);
criterion_main!(benches);