# openpaintboard-storage

`openpaintboard-storage` 是 OpenPaintboard 项目的存储组件，提供高性能的键值存储功能。

## 功能特性

- **异步操作**：所有存储操作都是异步的，提供高性能的并发访问
- **泛型支持**：支持任何实现了 `serde::Serialize` 和 `serde::Deserialize` 的类型
- **Trait 抽象**：通过 `Storage` trait 提供统一的存储接口
- **内存存储**：基于 Rustc 的 FxHashMap 实现的高性能内存数据库

## 核心接口

### Storage Trait

`Storage` trait 定义了统一的存储接口：

- `get<T>(&self, key: &str) -> StorageResult<Option<T>>` - 获取指定键的值
- `set<T>(&self, key: &str, value: T) -> StorageResult<()>` - 设置键值对
- `delete(&self, key: &str) -> StorageResult<bool>` - 删除指定键
- `exists(&self, key: &str) -> StorageResult<bool>` - 检查键是否存在
- `keys(&self) -> StorageResult<Vec<String>>` - 获取所有键

### MemoryStorage

基于 FxHashMap 的高性能内存存储实现，提供了线程安全的并发访问。

## 使用示例

```rust
use openpaintboard_storage::{Storage, MemoryStorage};

#[tokio::main]
async fn main() {
    // 创建内存存储实例
    let storage = MemoryStorage::new();

    // 设置键值对
    storage.set("key1", "value1").await.unwrap();
    
    // 获取值
    let value: Option<String> = storage.get("key1").await.unwrap();
    assert_eq!(value, Some("value1".to_string()));

    // 检查键是否存在
    assert!(storage.exists("key1").await.unwrap());

    // 删除键
    assert!(storage.delete("key1").await.unwrap());
}
```

## 错误处理

所有存储操作都返回 `StorageResult<T>`，这是一个 `Result<T, StorageError>` 类型的别名，支持以下错误类型：

- `StorageError::NotFound` - 键不存在
- `StorageError::SerializationError(String)` - 序列化/反序列化错误
- `StorageError::InternalError(String)` - 内部错误

## 依赖

- `tokio` - 异步运行时
- `serde` - 序列化/反序列化
- `serde_json` - JSON 序列化格式
- `rustc-hash` - 高性能哈希映射
- `async-trait` - 异步 trait 支持