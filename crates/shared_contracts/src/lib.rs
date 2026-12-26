//! Definiciones de contratos compartidos del ecosistema TraderApp.
//! ABI binaria (structs empaquetados a 1 byte, Little-Endian), CRC32,
//! escala numérica punto fijo y DTOs HTTP compartidos de la API.

#![allow(dead_code)]

use std::mem::offset_of;

/// Factor de escala global punto fijo: 10^8.
pub const SCALE: i64 = 100_000_000;

/// Conversión valor real -> entero escalado.
pub fn to_scaled(value: f64) -> i64 {
    (value * SCALE as f64).round() as i64
}

/// Conversión entero escalado -> valor real.
pub fn from_scaled(scaled: i64) -> f64 {
    scaled as f64 / SCALE as f64
}

// ---------------------------------------------------------------------------
// CRC32
// ---------------------------------------------------------------------------

/// Tabla CRC32 (polinomio reflejado 0xEDB88320).
static CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            crc = if crc & 1 == 1 { 0xEDB88320 ^ (crc >> 1) } else { crc >> 1 };
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// Calcula el CRC32 de un slice de bytes.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &byte in data {
        let index = ((crc ^ byte as u32) & 0xFF) as usize;
        crc = CRC32_TABLE[index] ^ (crc >> 8);
    }
    !crc
}

// ---------------------------------------------------------------------------
// Helpers Little-Endian para structs empaquetados (prohibido Cursor::get_*)
// ---------------------------------------------------------------------------

/// Lee un i64 little-endian desde un puntero sin alinear.
pub unsafe fn read_i64_le(ptr: *const u8) -> i64 {
    let bytes = std::slice::from_raw_parts(ptr, 8);
    i64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]])
}

/// Escribe un i64 little-endian en un puntero sin alinear.
pub unsafe fn write_i64_le(ptr: *mut u8, value: i64) {
    let bytes = value.to_le_bytes();
    let dst = std::slice::from_raw_parts_mut(ptr, 8);
    dst.copy_from_slice(&bytes);
}

/// Lee un u32 little-endian desde un puntero sin alinear.
pub unsafe fn read_u32_le(ptr: *const u8) -> u32 {
    let bytes = std::slice::from_raw_parts(ptr, 4);
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Escribe un u32 little-endian en un puntero sin alinear.
pub unsafe fn write_u32_le(ptr: *mut u8, value: u32) {
    let bytes = value.to_le_bytes();
    let dst = std::slice::from_raw_parts_mut(ptr, 4);
    dst.copy_from_slice(&bytes);
}

// ---------------------------------------------------------------------------
// Structs binarios empaquetados a 1 byte
// ---------------------------------------------------------------------------

/// Cabecera de mensaje (20 bytes).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct MsgHeader {
    pub magic: u16,        // 0xCAFE
    pub version: u16,      // protocolo v1.0.1
    pub msg_type: u8,      // 0x01 OrderCmd, 0x02 OrderAck, 0x03 ExecutionEvent, 0x04 POSITION_SNAPSHOT
    pub flags: u8,
    pub idempotency_id: u64,
    pub crc32: u32,        // CRC32 del payload
    pub payload_len: u32,  // longitud del payload en bytes
}

impl MsgHeader {
    pub const MAGIC: u16 = 0xCAFE;
    pub const SIZE: usize = 20;
}

/// Orden de ejecución (72 bytes).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct OrderCmd {
    pub header: MsgHeader,
    pub terminal_id: u32,
    pub symbol: [u8; 16],
    pub side: u8,          // 1 BUY, 2 SELL
    pub action: u8,        // 1 OPEN, 2 CLOSE
    pub volume_scaled: i64,
    pub price_scaled: i64,
    pub commission_scaled: i64,
    pub idempotency_id: u64,
}

impl OrderCmd {
    pub const SIZE: usize = 72;
}

/// Acuse de orden (24 bytes).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct OrderAck {
    pub header: MsgHeader,
    pub idempotency_id: u64,
    pub accepted: u8,
    pub error_code: u32,
}

impl OrderAck {
    pub const SIZE: usize = 24;
}

/// Evento de ejecución (64 bytes).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct ExecutionEvent {
    pub header: MsgHeader,
    pub terminal_id: u32,
    pub trade_id: u64,
    pub side: u8,
    pub action: u8,
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64,
    pub is_manual_close: u8,
    pub executed_at: i64,  // timestamp unix
}

impl ExecutionEvent {
    pub const SIZE: usize = 64;
}

/// Estados del trade (pertenecen exclusivamente a TradeState, no a Action).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeState {
    Open = 1,
    Partial = 2,
    Closed = 3,
    Reversado = 4,
}

/// Dirección del trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeDirection {
    Buy = 1,
    Sell = 2,
    Ambas = 3,
}

// ---------------------------------------------------------------------------
// DTOs HTTP compartidos de la API
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ExecutionDto {
    pub idempotency_id: String,
    pub trade_id: String,
    pub terminal_id: String,
    pub side: String,
    pub action: String,
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64,
    pub is_manual_close: bool,
    pub executed_at: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TradeDto {
    pub trade_id: String,
    pub account_id: String,
    pub symbol: String,
    pub direction: String,
    pub state: String,
    pub net_volume_scaled: i64,
    pub total_commission_scaled: i64,
    pub net_pnl_scaled: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct HealthDto {
    pub status: String,
    pub version: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_size_is_20() {
        assert_eq!(std::mem::size_of::<MsgHeader>(), MsgHeader::SIZE);
        assert_eq!(std::mem::size_of::<MsgHeader>(), 20);
    }

    #[test]
    fn order_cmd_size_is_72() {
        assert_eq!(std::mem::size_of::<OrderCmd>(), OrderCmd::SIZE);
        assert_eq!(std::mem::size_of::<OrderCmd>(), 72);
    }

    #[test]
    fn order_ack_size_is_24() {
        assert_eq!(std::mem::size_of::<OrderAck>(), OrderAck::SIZE);
        assert_eq!(std::mem::size_of::<OrderAck>(), 24);
    }

    #[test]
    fn execution_event_size_is_64() {
        assert_eq!(std::mem::size_of::<ExecutionEvent>(), ExecutionEvent::SIZE);
        assert_eq!(std::mem::size_of::<ExecutionEvent>(), 64);
    }

    #[test]
    fn offset_of_matches_packed() {
        // Verificar que offset_of funciona con structs packed.
        assert_eq!(offset_of!(MsgHeader, magic), 0);
        assert_eq!(offset_of!(MsgHeader, version), 2);
    }

    #[test]
    fn crc32_known_value() {
        // CRC32 de "123456789" = 0xCBF43926
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
    }

    #[test]
    fn scale_roundtrip() {
        let original: f64 = 123.456789;
        let scaled = to_scaled(original);
        let back = from_scaled(scaled);
        assert!((original - back).abs() < 1e-6);
    }
}
