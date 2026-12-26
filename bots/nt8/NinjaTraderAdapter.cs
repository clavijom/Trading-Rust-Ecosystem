using System;
using System.Runtime.InteropServices;

namespace TraderApp.Nt8.Adapter
{
    /// <summary>
    /// Adaptador delgado para NinjaTrader 8.
    /// Expone el core de protocolo/idempotencia/CRC32 a la plataforma NT8.
    /// </summary>
    public class NinjaTraderAdapter
    {
        public void Initialize()
        {
            // Registrar en el flujo de ejecuciones de NinjaTrader 8
            Console.WriteLine("[TraderApp.NT8] Adaptador inicializado.");
        }

        public void OnExecution(string idempotencyId, int state)
        {
            // Persistir idempotencia antes de enviar al bróker
            ProtocolCore.PersistIdempotency(Convert.ToUInt64(idempotencyId), state);
        }
    }
}
