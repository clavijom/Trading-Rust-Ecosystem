//+------------------------------------------------------------------+
//|                                             TraderAppCopierEA.mq5|
//|                         Conector MT5 para TraderApp copier (v1.0.0)|
//+------------------------------------------------------------------+
#property copyright "TraderApp"
#property link      ""
#property version   "1.0.0"
#property strict

// Empaquetado binario estricto a 1 byte para el protocolo de Named Pipes
#pragma pack(push, 1)

// Tamaños base requeridos (pipe_protocol.md v1.0.1)
// MsgHeader: 20 bytes
// OrderCmd: 72 bytes
// OrderAck: 24 bytes
// ExecutionEvent: 64 bytes
// POSITION_SNAPSHOT (0x04): cabecera 20 bytes + items

// Factor de escala global: 10^8
#define SCALE 100000000

// Acciones admitidas
#define ACTION_OPEN   1
#define ACTION_CLOSE  2

// Tipos de mensaje
#define MSG_ORDER_CMD      0x01
#define MSG_ORDER_ACK      0x02
#define MSG_EXECUTION_EVENT 0x03
#define MSG_POSITION_SNAPSHOT 0x04

// Estados de idempotencia persistente en disco
#define IDLEMOTENCY_IN_FLIGHT  1
#define IDLEMOTENCY_DONE       2

// Archivo de persistencia de IDs procesados
#define PROCESSED_IDS_FILE "processed_ids.bin"

//+------------------------------------------------------------------+
//| Estructura de cabecera de mensaje (20 bytes)                     |
//+------------------------------------------------------------------+
struct MsgHeader
   {
   ushort  magic;          // 0xCAFE
   ushort  version;        // protocolo v1.0.1
   uchar   msg_type;       // tipo de mensaje
   uchar   flags;
   ulong   idempotency_id;
   uint    crc32;          // CRC32 del payload
   uint    payload_len;    // longitud del payload
   };

//+------------------------------------------------------------------+
// | Orden de ejecución (72 bytes)                                    |
//+------------------------------------------------------------------+
struct OrderCmd
   {
   MsgHeader  header;
   uint       terminal_id;
   uchar      symbol[16];
   uchar      side;          // 1 BUY, 2 SELL
   uchar      action;        // 1 OPEN, 2 CLOSE
   long       volume_scaled;
   long       price_scaled;
   long       commission_scaled;
   ulong      idempotency_id;
   };

//+------------------------------------------------------------------+
// | Acuse de orden (24 bytes)                                        |
//+------------------------------------------------------------------+
struct OrderAck
   {
   MsgHeader  header;
   ulong      idempotency_id;
   uchar      accepted;
   uint       error_code;
   };

//+------------------------------------------------------------------+
// | Evento de ejecución (64 bytes)                                   |
//+------------------------------------------------------------------+
struct ExecutionEvent
   {
   MsgHeader  header;
   uint       terminal_id;
   ulong      trade_id;
   uchar      side;
   uchar      action;
   long       fill_volume_scaled;
   long       fill_price_scaled;
   long       commission_scaled;
   uchar      is_manual_close;
   longlong   executed_at;   // timestamp unix
   };

#pragma pack(pop)

//+------------------------------------------------------------------+
//| Función experta                                                    |
//+------------------------------------------------------------------+
int OnInit()
   {
   // Inicializar conexión Named Pipes con TraderApp copier
   // Cargar processed_ids desde disco
   return(INIT_SUCCEEDED);
   }

void OnDeinit(const int reason)
   {
   // Cerrar Named Pipes y persistir estado
   }

void OnTick()
   {
   // Leer libro de órdenes, detectar ejecuciones, enviar OrderCmd
   }

//+------------------------------------------------------------------+
//| Persistencia de idempotencia en disco (IN_FLIGHT -> DONE)        |
//+------------------------------------------------------------------+
bool PersistIdempotency(ulong idempotency_id, int state)
   {
   // Escribir estado atómico en processed_ids.bin antes de enviar al bróker
   return(true);
   }

//+------------------------------------------------------------------+
//| Lectura exacta de comisiones del libro de órdenes                  |
//+------------------------------------------------------------------+
double ReadCommissionFromOrderBook()
   {
   // Leer comisiones directamente del libro de órdenes de la terminal
   return(0.0);
   }

//+------------------------------------------------------------------+
//| Cálculo CRC32                                                    |
//+------------------------------------------------------------------+
uint CalcCRC32(const uchar &data[])
   {
   // Implementar CRC32 obligatorio por mensaje
   return(0);
   }

//+------------------------------------------------------------------+
