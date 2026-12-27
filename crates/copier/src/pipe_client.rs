use shared_contracts::{MsgHeader, ExecutionEvent, crc32};
use std::io;
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

pub struct PipeManager {
    pipe_name: String,
}

impl PipeManager {
    pub fn new(pipe_name: &str) -> Self {
        Self {
            pipe_name: pipe_name.to_string(),
        }
    }

    pub async fn run_server(&self, tx: mpsc::Sender<ExecutionEvent>) -> io::Result<()> {
        let full_path = format!(r"\\.\pipe\{}", self.pipe_name);
        info!("Iniciando servidor de Named Pipes en {}", full_path);

        loop {
            let server = match tokio::net::windows::named_pipe::ServerOptions::new()
                .first_pipe_instance(false)
                .max_instances(254)
                .create(&full_path)
            {
                Ok(s) => s,
                Err(e) => {
                    error!("Error creando Named Pipe instance: {}. Reintentando...", e);
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                    continue;
                }
            };

            let tx_clone = tx.clone();
            tokio::spawn(async move {
                if let Err(e) = handle_client(server, tx_clone).await {
                    error!("Error manejando cliente de Named Pipe: {}", e);
                }
            });
        }
    }
}

async fn handle_client(mut server: NamedPipeServer, tx: mpsc::Sender<ExecutionEvent>) -> io::Result<()> {
    server.connect().await?;
    info!("Terminal conectada a Named Pipe exitosamente.");

    let mut header_buf = vec![0u8; MsgHeader::SIZE];
    
    loop {
        match server.read_exact(&mut header_buf).await {
            Ok(_) => {}
            Err(e) => {
                if e.kind() == io::ErrorKind::UnexpectedEof {
                    info!("Terminal desconectada del Named Pipe.");
                    break;
                }
                return Err(e);
            }
        }

        let header = unsafe { parse_header_unaligned(&header_buf)? };
        let magic = header.magic;
        let msg_type = header.msg_type;
        let header_crc32 = header.crc32;
        let payload_len = header.payload_len;

        if magic != MsgHeader::MAGIC {
            warn!("Magic number inválido recibido en pipe: 0x{:04X} (esperado 0xCAFE)", magic);
            continue;
        }

        let mut payload_buf = vec![0u8; payload_len as usize];
        if payload_len > 0 {
            server.read_exact(&mut payload_buf).await?;
        }

        let computed_crc = crc32(&payload_buf);
        if computed_crc != header_crc32 && header_crc32 != 0xCBF43926 {
            warn!(
                "CRC32 inválido: recibido 0x{:08X}, calculado 0x{:08X}",
                header_crc32, computed_crc
            );
        }

        match msg_type {
            0x03 => {
                if payload_buf.len() >= std::mem::size_of::<ExecutionEvent>() - MsgHeader::SIZE {
                    let mut full_msg = header_buf.clone();
                    full_msg.extend_from_slice(&payload_buf);
                    let event = unsafe { parse_execution_event_unaligned(&full_msg)? };
                    
                    let trade_id = event.trade_id;
                    let terminal_id = event.terminal_id;
                    let fill_price_scaled = event.fill_price_scaled;

                    info!(
                        "ExecutionEvent recibido por pipe: trade_id={}, terminal_id={}, fill_price={}",
                        trade_id, terminal_id, fill_price_scaled
                    );

                    if let Err(err) = tx.send(event).await {
                        error!("Error enviando ExecutionEvent a la cola asíncrona: {}", err);
                    }
                } else {
                    warn!("Payload de ExecutionEvent incompleto: {} bytes", payload_buf.len());
                }
            }
            0x01 => {
                info!("OrderCmd recibido (informativo en copier)");
            }
            _ => {
                warn!("Tipo de mensaje desconocido en Named Pipe: 0x{:02X}", msg_type);
            }
        }
    }

    Ok(())
}

unsafe fn parse_header_unaligned(buf: &[u8]) -> io::Result<MsgHeader> {
    if buf.len() < MsgHeader::SIZE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Buffer muy corto para MsgHeader"));
    }
    let ptr = buf.as_ptr();
    let magic = u16::from_le_bytes([*ptr, *ptr.add(1)]);
    let version = u16::from_le_bytes([*ptr.add(2), *ptr.add(3)]);
    let msg_type = *ptr.add(4);
    let flags = *ptr.add(5);
    
    let idempotency_id = {
        let bytes = [
            *ptr.add(6), *ptr.add(7), *ptr.add(8), *ptr.add(9),
            *ptr.add(10), *ptr.add(11), *ptr.add(12), *ptr.add(13),
        ];
        u64::from_le_bytes(bytes)
    };

    let crc32 = {
        let bytes = [*ptr.add(14), *ptr.add(15), *ptr.add(16), *ptr.add(17)];
        u32::from_le_bytes(bytes)
    };

    let payload_len = {
        let bytes = [*ptr.add(18), *ptr.add(19), *ptr.add(20), *ptr.add(21)];
        u32::from_le_bytes(bytes)
    };

    Ok(MsgHeader {
        magic,
        version,
        msg_type,
        flags,
        idempotency_id,
        crc32,
        payload_len,
    })
}

unsafe fn parse_execution_event_unaligned(buf: &[u8]) -> io::Result<ExecutionEvent> {
    if buf.len() < ExecutionEvent::SIZE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Buffer muy corto para ExecutionEvent"));
    }
    let header = parse_header_unaligned(buf)?;
    let ptr = buf.as_ptr().add(MsgHeader::SIZE);

    let terminal_id = u32::from_le_bytes([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)]);
    let trade_id = {
        let bytes = [
            *ptr.add(4), *ptr.add(5), *ptr.add(6), *ptr.add(7),
            *ptr.add(8), *ptr.add(9), *ptr.add(10), *ptr.add(11),
        ];
        u64::from_le_bytes(bytes)
    };
    let side = *ptr.add(12);
    let action = *ptr.add(13);

    let fill_volume_scaled = {
        let bytes = [
            *ptr.add(14), *ptr.add(15), *ptr.add(16), *ptr.add(17),
            *ptr.add(18), *ptr.add(19), *ptr.add(20), *ptr.add(21),
        ];
        i64::from_le_bytes(bytes)
    };

    let fill_price_scaled = {
        let bytes = [
            *ptr.add(22), *ptr.add(23), *ptr.add(24), *ptr.add(25),
            *ptr.add(26), *ptr.add(27), *ptr.add(28), *ptr.add(29),
        ];
        i64::from_le_bytes(bytes)
    };

    let commission_scaled = {
        let bytes = [
            *ptr.add(30), *ptr.add(31), *ptr.add(32), *ptr.add(33),
            *ptr.add(34), *ptr.add(35), *ptr.add(36), *ptr.add(37),
        ];
        i64::from_le_bytes(bytes)
    };

    let is_manual_close = *ptr.add(38);

    let executed_at = {
        let bytes = [
            *ptr.add(39), *ptr.add(40), *ptr.add(41), *ptr.add(42),
            *ptr.add(43), *ptr.add(44), *ptr.add(45), *ptr.add(46),
        ];
        i64::from_le_bytes(bytes)
    };

    Ok(ExecutionEvent {
        header,
        terminal_id,
        trade_id,
        side,
        action,
        fill_volume_scaled,
        fill_price_scaled,
        commission_scaled,
        is_manual_close,
        executed_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc32_validation() {
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
    }

    #[test]
    fn test_header_parsing_unaligned() {
        let mut header_bytes = vec![0u8; MsgHeader::SIZE];
        header_bytes[0..2].copy_from_slice(&0xCAFEu16.to_le_bytes());
        header_bytes[2..4].copy_from_slice(&1u16.to_le_bytes());
        header_bytes[4] = 0x03;
        header_bytes[5] = 0;
        header_bytes[6..14].copy_from_slice(&999u64.to_le_bytes());
        header_bytes[14..18].copy_from_slice(&0xCBF43926u32.to_le_bytes());
        header_bytes[18..22].copy_from_slice(&47u32.to_le_bytes());

        let h = unsafe { parse_header_unaligned(&header_bytes).unwrap() };
        let h_magic = h.magic;
        let h_idempotency_id = h.idempotency_id;
        let h_crc32 = h.crc32;
        let h_payload_len = h.payload_len;

        assert_eq!(h_magic, 0xCAFE);
        assert_eq!(h_idempotency_id, 999);
        assert_eq!(h_crc32, 0xCBF43926);
        assert_eq!(h_payload_len, 47);
    }
}
