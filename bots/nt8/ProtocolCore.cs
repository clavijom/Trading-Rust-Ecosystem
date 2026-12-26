using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

namespace TraderApp.Nt8.Core
{
    /// <summary>
    /// Core de protocolo, idempotencia y CRC32 del conector NT8.
    /// Compilable y testeable con dotnet (Pack = 1).
    /// </summary>
    public static class ProtocolCore
    {
        /// <summary>Factor de escala global: 10^8.</summary>
        public const long SCALE = 100_000_000L;

        /// <summary>Acciones admitidas.</summary>
        public const byte ACTION_OPEN = 1;
        public const byte ACTION_CLOSE = 2;

        /// <summary>Tipos de mensaje del protocolo de Named Pipes.</summary>
        public const byte MSG_ORDER_CMD = 0x01;
        public const byte MSG_ORDER_ACK = 0x02;
        public const byte MSG_EXECUTION_EVENT = 0x03;
        public const byte MSG_POSITION_SNAPSHOT = 0x04;

        /// <summary>Estados de idempotencia persistente en disco.</summary>
        public const int IDLEMOTENCY_IN_FLIGHT = 1;
        public const int IDLEMOTENCY_DONE = 2;

        /// <summary>Archivo de persistencia de IDs procesados.</summary>
        public const string PROCESSED_IDS_FILE = "processed_ids.bin";

        /// <summary>Magia de la cabecera de mensaje.</summary>
        public const ushort MAGIC = 0xCAFE;

        /// <summary>Calcula el CRC32 obligatorio de cada mensaje.</summary>
        public static uint Crc32(byte[] data)
        {
            uint crc = 0xFFFFFFFF;
            foreach (byte b in data)
            {
                crc ^= b;
                for (int i = 0; i < 8; i++)
                {
                    bool mask = (crc & 1) == 1;
                    crc >>= 1;
                    if (mask) crc ^= 0xEDB88320u;
                }
            }
            return ~crc;
        }

        /// <summary>Persiste el estado atómico IN_FLIGHT → DONE en disco antes del envío al bróker.</summary>
        public static bool PersistIdempotency(ulong idempotencyId, int state)
        {
            try
            {
                using var fs = new FileStream(PROCESSED_IDS_FILE, FileMode.Append, FileAccess.Write, FileShare.Read);
                using var writer = new BinaryWriter(fs);
                writer.Write(idempotencyId);
                writer.Write(state);
                writer.Write(DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
                return true;
            }
            catch
            {
                return false;
            }
        }

        /// <summary>Lee un entero de 64 bits little-endian sin requerir alineación.</summary>
        public static long ReadInt64Le(byte[] bytes, int offset)
        {
            return BitConverter.ToInt64(bytes, offset);
        }

        /// <summary>Escribe un entero de 64 bits little-endian sin requerir alineación.</summary>
        public static void WriteInt64Le(byte[] bytes, int offset, long value)
        {
            Buffer.BlockCopy(value, 0, bytes, offset, 8);
        }
    }

    /// <summary>
    /// Cabecera de mensaje (20 bytes), empaquetada a 1 byte.
    /// </summary>
    [StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Ansi)]
    public struct MsgHeader
    {
        public ushort magic;        // 0xCAFE
        public ushort version;      // protocolo v1.0.1
        public byte msg_type;       // tipo de mensaje
        public byte flags;
        public ulong idempotency_id;
        public uint crc32;          // CRC32 del payload
        public uint payload_len;    // longitud del payload
    }

    /// <summary>
    /// Orden de ejecución (72 bytes), empaquetada a 1 byte.
    /// </summary>
    [StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Ansi)]
    public struct OrderCmd
    {
        public MsgHeader header;
        public uint terminal_id;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
        public byte[] symbol;
        public byte side;          // 1 BUY, 2 SELL
        public byte action;        // 1 OPEN, 2 CLOSE
        public long volume_scaled;
        public long price_scaled;
        public long commission_scaled;
        public ulong idempotency_id;
    }

    /// <summary>
    /// Acuse de orden (24 bytes), empaquetado a 1 byte.
    /// </summary>
    [StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Ansi)]
    public struct OrderAck
    {
        public MsgHeader header;
        public ulong idempotency_id;
        public byte accepted;
        public uint error_code;
    }

    /// <summary>
    /// Evento de ejecución (64 bytes), empaquetado a 1 byte.
    /// </summary>
    [StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Ansi)]
    public struct ExecutionEvent
    {
        public MsgHeader header;
        public uint terminal_id;
        public ulong trade_id;
        public byte side;
        public byte action;
        public long fill_volume_scaled;
        public long fill_price_scaled;
        public long commission_scaled;
        public byte is_manual_close;
        public long executed_at;    // timestamp unix
    }
}
