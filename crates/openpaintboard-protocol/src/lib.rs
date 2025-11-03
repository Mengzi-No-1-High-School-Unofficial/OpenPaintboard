use byteorder::{ByteOrder, LittleEndian, ReadBytesExt, WriteBytesExt};
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Read};
use uuid::Uuid;

// HTTP API 相关结构

/// RGB颜色结构
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// 获取版面响应 - 二进制数据流（RGB数据）
pub struct BoardData {
    pub data: Vec<u8>,
}

impl BoardData {
    /// 从字节数组创建BoardData
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        BoardData { data: bytes }
    }

    /// 将版面数据解析为颜色数组 (x, y) -> color
    pub fn get_color_at(&self, x: usize, y: usize) -> Option<Color> {
        if x >= 1000 || y >= 600 {
            return None;
        }
        
        let index = y * 1000 * 3 + x * 3;
        if index + 2 >= self.data.len() {
            return None;
        }
        
        let r = self.data[index];
        let g = self.data[index + 1];
        let b = self.data[index + 2];
        
        Some(Color { r, g, b })
    }
}

/// 获取Token请求参数
#[derive(Serialize, Deserialize)]
pub struct GetTokenRequest {
    pub uid: u32,
    pub access_key: String,
}

/// 获取Token响应
#[derive(Serialize, Deserialize)]
pub struct DataResponse<T> {
    pub data: Option<T>,
    pub error: Option<String>,
}

/// Token响应结构
#[derive(Serialize, Deserialize)]
pub struct TokenResponse {
    pub token: Option<String>,
    pub error_type: Option<TokenErrorType>,
}

/// Token错误类型
#[derive(Serialize, Deserialize)]
pub enum TokenErrorType {
    #[serde(rename = "INVALID_ACCESS_KEY")]
    InvalidAccessKey,
    #[serde(rename = "UID_MISMATCH")]
    UidMismatch,
    #[serde(rename = "SERVER_ERROR")]
    ServerError,
    #[serde(rename = "BAD_REQUEST")]
    BadRequest,
}

// WebSocket API 相关结构

/// WebSocket数据包操作码
#[repr(u8)]
pub enum OpCode {
    /// 服务端心跳请求
    ServerHeartbeat = 0xfc,
    /// 客户端心跳响应
    ClientHeartbeat = 0xfb,
    /// 绘画消息
    PaintMessage = 0xfa,
    /// 绘画结果
    PaintResult = 0xff,
    /// 绘画操作
    PaintOperation = 0xfe,
}

impl From<u8> for OpCode {
    fn from(value: u8) -> Self {
        match value {
            0xfc => OpCode::ServerHeartbeat,
            0xfb => OpCode::ClientHeartbeat,
            0xfa => OpCode::PaintMessage,
            0xff => OpCode::PaintResult,
            0xfe => OpCode::PaintOperation,
            _ => panic!("Unknown opcode: {}", value),
        }
    }
}

/// WebSocket数据包
pub enum Packet {
    /// 服务端心跳请求 (0xfc)
    ServerHeartbeat,
    /// 客户端心跳响应 (0xfb)
    ClientHeartbeat,
    /// 绘画消息 (0xfa) - (x, y, r, g, b)
    PaintMessage { x: u16, y: u16, r: u8, g: u8, b: u8 },
    /// 绘画结果 (0xff) - (id, status_code)
    PaintResult { id: u32, status_code: u8 },
    /// 绘画操作 (0xfe) - (x, y, r, g, b, uid, token, request_id)
    PaintOperation { 
        x: u16, 
        y: u16, 
        r: u8, 
        g: u8, 
        b: u8, 
        uid: u32, 
        token: Uuid, 
        request_id: u32 
    },
}

impl Packet {
    /// 将数据包序列化为字节数组
    pub fn serialize(&self) -> io::Result<Vec<u8>> {
        let mut buffer = Vec::new();
        
        match self {
            Packet::ServerHeartbeat => {
                buffer.push(OpCode::ServerHeartbeat as u8);
            }
            Packet::ClientHeartbeat => {
                buffer.push(OpCode::ClientHeartbeat as u8);
            }
            Packet::PaintMessage { x, y, r, g, b } => {
                buffer.push(OpCode::PaintMessage as u8);
                buffer.write_u16::<LittleEndian>(*x)?;
                buffer.write_u16::<LittleEndian>(*y)?;
                buffer.push(*r);
                buffer.push(*g);
                buffer.push(*b);
            }
            Packet::PaintResult { id, status_code } => {
                buffer.push(OpCode::PaintResult as u8);
                buffer.write_u32::<LittleEndian>(*id)?;
                buffer.push(*status_code);
            }
            Packet::PaintOperation { x, y, r, g, b, uid, token, request_id } => {
                buffer.push(OpCode::PaintOperation as u8);
                buffer.write_u16::<LittleEndian>(*x)?;
                buffer.write_u16::<LittleEndian>(*y)?;
                buffer.push(*r);
                buffer.push(*g);
                buffer.push(*b);
                
                // 将uid拆分为3个字节（Uint24）
                let uid_bytes = uid.to_le_bytes();
                buffer.extend_from_slice(&uid_bytes[..3]);
                
                // 添加UUID（16字节）
                buffer.extend_from_slice(token.as_bytes());
                
                // 添加请求ID（4字节）
                buffer.write_u32::<LittleEndian>(*request_id)?;
            }
        }
        
        Ok(buffer)
    }

    /// 从字节数组反序列化数据包
    pub fn deserialize(data: &[u8]) -> io::Result<Self> {
        if data.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Empty packet"));
        }

        let opcode = OpCode::from(data[0]);
        let mut cursor = Cursor::new(&data[1..]);

        match opcode {
            OpCode::ServerHeartbeat => Ok(Packet::ServerHeartbeat),
            OpCode::ClientHeartbeat => Ok(Packet::ClientHeartbeat),
            OpCode::PaintMessage => {
                let pos = cursor.position() as usize;
                let remaining = cursor.get_ref().len() - pos;
                if remaining < 7 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid PaintMessage packet length"));
                }
                
                let x = cursor.read_u16::<LittleEndian>()?;
                let y = cursor.read_u16::<LittleEndian>()?;
                let r = cursor.read_u8()?;
                let g = cursor.read_u8()?;
                let b = cursor.read_u8()?;

                Ok(Packet::PaintMessage { x, y, r, g, b })
            }
            OpCode::PaintResult => {
                let pos = cursor.position() as usize;
                let remaining = cursor.get_ref().len() - pos;
                if remaining < 5 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid PaintResult packet length"));
                }
                
                let id = cursor.read_u32::<LittleEndian>()?;
                let status_code = cursor.read_u8()?;

                Ok(Packet::PaintResult { id, status_code })
            }
            OpCode::PaintOperation => {
                let pos = cursor.position() as usize;
                let remaining = cursor.get_ref().len() - pos;
                if remaining < 29 { // 2+2+1+1+3+16+4 = 29
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid PaintOperation packet length"));
                }
                
                let x = cursor.read_u16::<LittleEndian>()?;
                let y = cursor.read_u16::<LittleEndian>()?;
                let r = cursor.read_u8()?;
                let g = cursor.read_u8()?;
                let b = cursor.read_u8()?;
                
                // 读取uid（3字节）- 需要扩展为u32
                let mut uid_bytes = [0u8; 4];
                uid_bytes[0] = cursor.read_u8()?;
                uid_bytes[1] = cursor.read_u8()?;
                uid_bytes[2] = cursor.read_u8()?;
                let uid = LittleEndian::read_u32(&uid_bytes);
                
                // 读取UUID（16字节）
                let mut uuid_bytes = [0u8; 16];
                cursor.read_exact(&mut uuid_bytes)?;
                let token = Uuid::from_bytes(uuid_bytes);
                
                // 读取请求ID（4字节）
                let request_id = cursor.read_u32::<LittleEndian>()?;

                Ok(Packet::PaintOperation { x, y, r, g, b, uid, token, request_id })
            }
        }
    }
}

/// 绘画结果状态码
pub enum PaintStatusCode {
    Success = 0xef,
    Cooling = 0xee,
    InvalidToken = 0xed,
    InvalidFormat = 0xec,
    NoPermission = 0xeb,
    ServerError = 0xea,
}

impl From<u8> for PaintStatusCode {
    fn from(value: u8) -> Self {
        match value {
            0xef => PaintStatusCode::Success,
            0xee => PaintStatusCode::Cooling,
            0xed => PaintStatusCode::InvalidToken,
            0xec => PaintStatusCode::InvalidFormat,
            0xeb => PaintStatusCode::NoPermission,
            0xea => PaintStatusCode::ServerError,
            _ => panic!("Unknown paint status code: {}", value),
        }
    }
}

/// WebSocket连接断开状态码
pub enum CloseStatusCode {
    PingTimeout = 1001,
    ProtocolViolation = 1002,
    ConnectionLimitExceeded = 1008,
    MessageTooBig = 1009,
    ServerErrorProcessing = 1011,
}

impl From<u16> for CloseStatusCode {
    fn from(value: u16) -> Self {
        match value {
            1001 => CloseStatusCode::PingTimeout,
            1002 => CloseStatusCode::ProtocolViolation,
            1008 => CloseStatusCode::ConnectionLimitExceeded,
            1009 => CloseStatusCode::MessageTooBig,
            1011 => CloseStatusCode::ServerErrorProcessing,
            _ => panic!("Unknown close status code: {}", value),
        }
    }
}

/// 用于处理粘包的数据包解析器
pub struct PacketParser {
    buffer: Vec<u8>,
}

impl PacketParser {
    pub fn new() -> Self {
        PacketParser {
            buffer: Vec::new(),
        }
    }

    /// 添加数据到缓冲区
    pub fn append_data(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    /// 解析缓冲区中的完整数据包
    pub fn parse_packets(&mut self) -> io::Result<Vec<Packet>> {
        let mut packets = Vec::new();
        let mut offset = 0;

        while offset < self.buffer.len() {
            if offset >= self.buffer.len() {
                break;
            }

            let opcode = self.buffer[offset];
            let packet = match OpCode::from(opcode) {
                OpCode::ServerHeartbeat | OpCode::ClientHeartbeat => {
                    offset += 1;
                    Packet::deserialize(&self.buffer[offset-1..offset])?
                }
                OpCode::PaintMessage => {
                    if offset + 8 > self.buffer.len() {
                        break; // 不完整的包
                    }
                    let packet_data = &self.buffer[offset..offset + 8];
                    offset += 8;
                    Packet::deserialize(packet_data)?
                }
                OpCode::PaintResult => {
                    if offset + 6 > self.buffer.len() {
                        break; // 不完整的包
                    }
                    let packet_data = &self.buffer[offset..offset + 6];
                    offset += 6;
                    Packet::deserialize(packet_data)?
                }
                OpCode::PaintOperation => {
                    if offset + 30 > self.buffer.len() {
                        break; // 不完整的包
                    }
                    let packet_data = &self.buffer[offset..offset + 30];
                    offset += 30;
                    Packet::deserialize(packet_data)?
                }
            };

            packets.push(packet);
        }

        // 移除已处理的数据
        if offset > 0 {
            self.buffer.drain(..offset);
        }

        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paint_operation_serialization() {
        let packet = Packet::PaintOperation {
            x: 100,
            y: 200,
            r: 255,
            g: 128,
            b: 64,
            uid: 12345,
            token: Uuid::new_v4(),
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

    #[test]
    fn test_paint_message_serialization() {
        let packet = Packet::PaintMessage {
            x: 500,
            y: 300,
            r: 100,
            g: 150,
            b: 200,
        };

        let serialized = packet.serialize().unwrap();
        let deserialized = Packet::deserialize(&serialized).unwrap();

        match deserialized {
            Packet::PaintMessage { x, y, r, g, b } => {
                assert_eq!(x, 500);
                assert_eq!(y, 300);
                assert_eq!(r, 100);
                assert_eq!(g, 150);
                assert_eq!(b, 200);
            }
            _ => panic!("Deserialized to wrong packet type"),
        }
    }

    #[test]
    fn test_get_board_color() {
        let mut board_data = vec![0u8; 1000 * 600 * 3]; // 600*1000*3 bytes for RGB data
        board_data[0] = 255; // R
        board_data[1] = 128; // G
        board_data[2] = 64; // B
        
        let board = BoardData::from_bytes(board_data);
        let color = board.get_color_at(0, 0);
        assert_eq!(color, Some(Color { r: 255, g: 128, b: 64 }));
        
        // 测试颜色的字符串表示
        if let Some(c) = color {
            assert_eq!(format!("{}", c), "ff8040");
        }
    }
}