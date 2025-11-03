use async_trait::async_trait;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// 存储错误类型
#[derive(Debug, Clone)]
pub enum StorageError {
    NotFound,
    SerializationError(String),
    InternalError(String),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::NotFound => write!(f, "Key not found"),
            StorageError::SerializationError(msg) => write!(f, "Serialization error: {}", msg),
            StorageError::InternalError(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}

impl std::error::Error for StorageError {}

/// 存储结果类型
pub type StorageResult<T> = Result<T, StorageError>;

/// 存储 trait 抽象接口
/// 提供基本的 KV 存储功能（支持异步）
#[async_trait]
pub trait Storage: Send + Sync {
    /// 获取指定键的值
    async fn get<T>(&self, key: &str) -> StorageResult<Option<T>>
    where
        T: serde::de::DeserializeOwned + Send;

    /// 设置键值对
    async fn set<T>(&self, key: &str, value: T) -> StorageResult<()>
    where
        T: serde::Serialize + Send;

    /// 删除指定键
    async fn delete(&self, key: &str) -> StorageResult<bool>;

    /// 检查键是否存在
    async fn exists(&self, key: &str) -> StorageResult<bool>;

    /// 获取所有键
    async fn keys(&self) -> StorageResult<Vec<String>>;
}

/// 基于 FxHashMap 的高性能本地内存数据库实现
pub struct MemoryStorage {
    data: Arc<RwLock<FxHashMap<String, Vec<u8>>>>,
}

impl MemoryStorage {
    /// 创建新的内存存储实例
    pub fn new() -> Self {
        MemoryStorage {
            data: Arc::new(RwLock::new(FxHashMap::default())),
        }
    }

    /// 清空所有数据
    pub async fn clear(&self) -> StorageResult<()> {
        let mut map = self.data.write().await;
        map.clear();
        Ok(())
    }

    /// 获取存储的大小
    pub async fn len(&self) -> usize {
        let map = self.data.read().await;
        map.len()
    }

    /// 检查存储是否为空
    pub async fn is_empty(&self) -> bool {
        let map = self.data.read().await;
        map.is_empty()
    }
}

#[async_trait]
impl Storage for MemoryStorage {
    async fn get<T>(&self, key: &str) -> StorageResult<Option<T>>
    where
        T: serde::de::DeserializeOwned + Send,
    {
        let map = self.data.read().await;
        match map.get(key) {
            Some(bytes) => {
                let value = serde_json::from_slice(bytes)
                    .map_err(|e| StorageError::SerializationError(e.to_string()))?;
                Ok(Some(value))
            }
            None => Ok(None),
        }
    }

    async fn set<T>(&self, key: &str, value: T) -> StorageResult<()>
    where
        T: serde::Serialize + Send,
    {
        let serialized = serde_json::to_vec(&value)
            .map_err(|e| StorageError::SerializationError(e.to_string()))?;
        
        let mut map = self.data.write().await;
        map.insert(key.to_string(), serialized);
        Ok(())
    }

    async fn delete(&self, key: &str) -> StorageResult<bool> {
        let mut map = self.data.write().await;
        Ok(map.remove(key).is_some())
    }

    async fn exists(&self, key: &str) -> StorageResult<bool> {
        let map = self.data.read().await;
        Ok(map.contains_key(key))
    }

    async fn keys(&self) -> StorageResult<Vec<String>> {
        let map = self.data.read().await;
        Ok(map.keys().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_memory_storage_basic_operations() {
        let storage = MemoryStorage::new();

        // 测试设置和获取
        storage.set("key1", "value1").await.unwrap();
        let value: Option<String> = storage.get("key1").await.unwrap();
        assert_eq!(value, Some("value1".to_string()));

        // 测试不存在的键
        let value: Option<String> = storage.get("nonexistent").await.unwrap();
        assert_eq!(value, None);

        // 测试存在性检查
        assert!(storage.exists("key1").await.unwrap());
        assert!(!storage.exists("nonexistent").await.unwrap());

        // 测试删除
        assert!(storage.delete("key1").await.unwrap());
        assert!(!storage.exists("key1").await.unwrap());

        // 测试删除不存在的键
        assert!(!storage.delete("nonexistent").await.unwrap());
    }

    #[tokio::test]
    async fn test_memory_storage_complex_types() {
        let storage = MemoryStorage::new();

        // 测试复杂类型
        let data = vec![1, 2, 3, 4, 5];
        storage.set("numbers", data.clone()).await.unwrap();
        let retrieved: Option<Vec<i32>> = storage.get("numbers").await.unwrap();
        assert_eq!(retrieved, Some(data));

        // 测试结构体
        #[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq, Clone)]
        struct TestStruct {
            id: u32,
            name: String,
        }

        let test_struct = TestStruct {
            id: 123,
            name: "test".to_string(),
        };
        
        storage.set("struct", test_struct.clone()).await.unwrap();
        let retrieved: Option<TestStruct> = storage.get("struct").await.unwrap();
        assert_eq!(retrieved, Some(test_struct));
    }

    #[tokio::test]
    async fn test_memory_storage_keys() {
        let storage = MemoryStorage::new();

        storage.set("key1", "value1").await.unwrap();
        storage.set("key2", "value2").await.unwrap();
        storage.set("key3", "value3").await.unwrap();

        let keys = storage.keys().await.unwrap();
        assert_eq!(keys.len(), 3);
        assert!(keys.contains(&"key1".to_string()));
        assert!(keys.contains(&"key2".to_string()));
        assert!(keys.contains(&"key3".to_string()));
    }

    #[tokio::test]
    async fn test_memory_storage_clear() {
        let storage = MemoryStorage::new();

        storage.set("key1", "value1").await.unwrap();
        storage.set("key2", "value2").await.unwrap();
        assert_eq!(storage.len().await, 2);

        storage.clear().await.unwrap();
        assert_eq!(storage.len().await, 0);
        assert!(storage.is_empty().await);
    }
}