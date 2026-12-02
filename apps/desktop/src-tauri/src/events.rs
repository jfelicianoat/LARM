//! Puente SSE de eventos del daemon (P120; spec §107.3, contrato 07/P113).
//!
//! El shell Tauri se suscribe a `GET /api/v1/events` (SSE de P113 con el
//! token del principal `desktop`, que nunca sale del backend) y reenvía cada
//! evento al WebView como evento de Tauri `larm-event` con su tipo e `id`.
//! La reconexión usa retardo fijo (5 s) — sin polling agresivo: el stream es
//! push del daemon — y envía `Last-Event-ID` con el último `id:` visto para
//! que el replay durable del daemon reenvíe lo ocurrido durante el corte.
//! Un frame `event: resync_required` (cola llena en el daemon) fuerza la
//! reconexión inmediata con ese cursor. El comando devuelve de inmediato; la
//! suscripción vive mientras el shell esté abierto (una sola, protegida con
//! `Once`).

use futures_util::StreamExt;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::api::ApiTransport;

/// Evento reenviado al WebView (envelope mínimo del catálogo P113).
#[derive(Debug, Clone, Serialize)]
pub struct LarmEvent {
    pub event_id: String,
    pub event_type: String,
}

/// Nombre del evento de Tauri por el que llega cada evento del daemon.
pub const LARM_EVENT_CHANNEL: &str = "larm-event";

/// Estado compartido de la suscripción: una única tarea de eventos por shell.
#[derive(Default)]
pub struct EventsTask {
    started: AtomicBool,
}

/// Acumulador de frames SSE entre chunks de red.
///
/// Un frame puede llegar partido entre dos chunks (o varios frames en uno):
/// acumular bytes y procesar sólo líneas completas evita perder o truncar
/// eventos por la segmentación de TCP. Los bytes se acumulan crudos y cada
/// línea completa se decodifica después, de modo que un carácter multibyte
/// partido entre chunks no se corrompe.
#[derive(Default)]
pub struct SseFrameParser {
    buffer: Vec<u8>,
    pending_type: Option<String>,
    /// Último `id:` visto (cursor para la cabecera `Last-Event-ID`).
    pub last_event_id: Option<String>,
    resync: bool,
}

impl SseFrameParser {
    /// Procesa un chunk crudo, emitiendo cada frame completo que cierre.
    pub fn feed(&mut self, chunk: &[u8], emit: &mut dyn FnMut(LarmEvent)) {
        self.buffer.extend_from_slice(chunk);
        while let Some(pos) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let line_bytes: Vec<u8> = self.buffer.drain(..=pos).collect();
            let mut line =
                String::from_utf8_lossy(&line_bytes[..line_bytes.len() - 1]).into_owned();
            if line.ends_with('\r') {
                line.pop();
            }
            if let Some(rest) = line.strip_prefix("id: ") {
                self.last_event_id = Some(rest.trim().to_string());
            } else if let Some(value) = line.strip_prefix("event: ") {
                let trimmed = value.trim();
                if trimmed == "resync_required" {
                    // El daemon pidió resincronizar: no llega al WebView;
                    // el bucle reconecta ya con el último cursor válido.
                    self.pending_type = None;
                    self.resync = true;
                } else if !trimmed.is_empty() {
                    self.pending_type = Some(trimmed.to_string());
                }
            } else if line.is_empty() {
                if let Some(event_type) = self.pending_type.take() {
                    emit(LarmEvent {
                        event_id: self.last_event_id.clone().unwrap_or_default(),
                        event_type,
                    });
                }
            }
        }
    }

    /// ¿Se pidió resincronizar? Consume la señal.
    pub fn take_resync(&mut self) -> bool {
        std::mem::take(&mut self.resync)
    }

    /// Descarta el frame incompleto de un intento anterior: al reconectar el
    /// daemon reenvía lo perdido vía replay; mezclar bytes de dos streams
    /// corrompería la primera línea.
    pub fn reset_frame(&mut self) {
        self.buffer.clear();
        self.pending_type = None;
    }
}

fn spawn_event_loop(state: tauri::State<'_, EventsTask>, transport: ApiTransport, app: AppHandle) {
    let already = state.started.swap(true, Ordering::SeqCst);
    if already {
        return; // una sola suscripción por shell
    }
    tauri::async_runtime::spawn(async move {
        // Cliente dedicado SIN timeout total: el SSE es push de larga vida
        // con keep-alive del daemon; un timeout total lo mataría cada minuto.
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("cliente SSE del shell");
        let mut parser = SseFrameParser::default();
        loop {
            let Ok(session) = transport.session_for_events().await else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            };
            let mut request = http
                .get(format!("{}/api/v1/events", session.base))
                .bearer_auth(&session.token)
                .header("accept", "text/event-stream");
            if let Some(cursor) = &parser.last_event_id {
                request = request.header("Last-Event-ID", cursor);
            }
            let Ok(response) = request.send().await else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            };
            let status = response.status();
            if !status.is_success() {
                // 401: el token rotó; el siguiente intento renueva la sesión.
                transport.invalidate_session().await;
                // 410 EVENT_CURSOR_EXPIRED / 400 event_cursor_invalid: el
                // cursor ya no cabe en la ventana de replay; se suelta y la
                // reconexión continúa desde el estado actual del daemon.
                if status.as_u16() == 410 || status.as_u16() == 400 {
                    parser.last_event_id = None;
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            parser.reset_frame();
            let mut stream = response.bytes_stream();
            let mut resynced = false;
            loop {
                let chunk = match stream.next().await {
                    Some(Ok(chunk)) => chunk,
                    _ => break,
                };
                parser.feed(&chunk, &mut |event| {
                    let _ = app.emit(LARM_EVENT_CHANNEL, event);
                });
                if parser.take_resync() {
                    // El daemon pidió resincronizar: reconectar ya (sin
                    // retardo); el replay con el cursor reenvía lo perdido.
                    resynced = true;
                    break;
                }
            }
            // El stream terminó (apagado ordenado, corte o resync): tras un
            // corte se reconecta con retardo — el apagado ordenado cierra el
            // shell entero — y el replay con Last-Event-ID reenvía lo
            // ocurrido durante el hueco.
            if !resynced {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    });
}

/// Comando del frontend: arranca (una vez) el puente de eventos.
///
/// # Errors
/// Sólo los del arranque del runtime de Tauri (el bucle vive en background).
#[tauri::command]
pub async fn api_events(
    state: tauri::State<'_, EventsTask>,
    transport: tauri::State<'_, ApiTransport>,
    app: AppHandle,
) -> Result<(), String> {
    spawn_event_loop(state, transport.inner().clone(), app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{LarmEvent, SseFrameParser};

    fn collect_feed(parser: &mut SseFrameParser, chunks: &[&[u8]]) -> Vec<LarmEvent> {
        let mut events = Vec::new();
        for chunk in chunks {
            parser.feed(chunk, &mut |event| events.push(event));
        }
        events
    }

    fn frame(id: &str, kind: &str) -> String {
        format!("id: {id}\nevent: {kind}\ndata: {{}}\n\n")
    }

    #[test]
    fn comentarios_y_heartbeats_no_emiten_nada() {
        let mut parser = SseFrameParser::default();
        let events = collect_feed(&mut parser, &[b": conectado\n: heartbeat\ndata: {}\n\n"]);
        assert!(events.is_empty());
        assert_eq!(parser.last_event_id, None);
    }

    #[test]
    fn frame_partido_entre_dos_chunks_se_emite_una_vez() {
        let mut parser = SseFrameParser::default();
        let full = frame("7", "download.state_changed");
        let (first, second) = full.split_at(full.len() / 2);
        let events = collect_feed(&mut parser, &[first.as_bytes(), second.as_bytes()]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "download.state_changed");
        assert_eq!(events[0].event_id, "7");
        assert_eq!(parser.last_event_id.as_deref(), Some("7"));
    }

    #[test]
    fn varios_frames_en_un_chunk_emiten_todos() {
        let mut parser = SseFrameParser::default();
        let payload = format!(
            ": conectado\n{}{}evento\n",
            frame("1", "a"),
            frame("2", "b")
        );
        let events = collect_feed(&mut parser, &[payload.as_bytes()]);
        let kinds: Vec<&str> = events.iter().map(|e| e.event_type.as_str()).collect();
        assert_eq!(kinds, ["a", "b"]);
        assert_eq!(events[1].event_id, "2");
    }

    #[test]
    fn caracter_multibyte_partido_no_se_corrompe() {
        let mut parser = SseFrameParser::default();
        let mut line = "event: storage.state_changed\n".to_string();
        line.push_str("data: {\"texto\":\"áéñ\"}\n\n");
        let bytes = line.as_bytes();
        // Cortar dentro de un carácter multibyte.
        let cut = bytes.len() - 6;
        let events = collect_feed(&mut parser, &[&bytes[..cut], &bytes[cut..]]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "storage.state_changed");
    }

    #[test]
    fn resync_se_señala_y_consumo_lo_limpia() {
        let mut parser = SseFrameParser::default();
        let events = collect_feed(&mut parser, &[b"event: resync_required\ndata: {}\n\n"]);
        assert!(events.is_empty());
        assert!(parser.take_resync());
        assert!(!parser.take_resync());
    }

    #[test]
    fn reset_frame_descarta_linea_incompleta_del_intento_anterior() {
        let mut parser = SseFrameParser::default();
        collect_feed(&mut parser, &[b"event: model.sta"]);
        parser.reset_frame();
        let events = collect_feed(&mut parser, &[b"event: notification.created\ndata: {}\n\n"]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "notification.created");
        assert_eq!(events[0].event_id, "");
    }
}
