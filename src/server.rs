use crate::data::{load_freesr, parse_freesr_str, FreesrRoot, GameData};
use crate::sim::BattleSim;
use crate::types::{ActionChoice, SimConfig};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MAX_BODY_BYTES: usize = 32 * 1024 * 1024; // 32 MB max upload size

struct AppState {
    game_data: GameData,
    freesr: Mutex<FreesrRoot>,
    freesr_path: PathBuf,
    freesr_source: Mutex<String>,
    web_dir: PathBuf,
    interactive: Mutex<Option<BattleSim>>,
}

#[derive(Deserialize)]
struct ActReq {
    choice: ActionChoice,
}

#[derive(Deserialize)]
struct UltReq {
    char_id: String,
    target_ally: Option<String>,
}

#[derive(Deserialize)]
struct FreesrImportEnvelope {
    filename: Option<String>,
    raw_json: Option<String>,
    data: Option<serde_json::Value>,
    #[serde(default)]
    persist: bool,
    config: Option<SimConfig>,
}

#[derive(Deserialize, Default)]
struct FreesrResetReq {
    config: Option<SimConfig>,
}

pub fn run_server(
    port: u16,
    game_data: GameData,
    freesr: FreesrRoot,
    freesr_path: PathBuf,
    web_dir: PathBuf,
) -> Result<(), String> {
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).map_err(|e| format!("Failed to bind {}: {}", addr, e))?;
    println!("HSR Battle Simulator Server listening on http://{}", addr);

    let initial_source = freesr_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("8-cost-freesr-data.json")
        .to_string();

    let state = Arc::new(AppState {
        game_data,
        freesr: Mutex::new(freesr),
        freesr_path,
        freesr_source: Mutex::new(initial_source),
        web_dir,
        interactive: Mutex::new(None),
    });

    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let st = Arc::clone(&state);
                std::thread::spawn(move || {
                    handle_connection(s, &st);
                });
            }
            Err(e) => eprintln!("Accept error: {}", e),
        }
    }
    Ok(())
}

fn current_ranks(report: &crate::sim::SimReport) -> BTreeMap<String, u32> {
    report
        .characters
        .iter()
        .map(|c| (c.char_id.clone(), c.rank))
        .collect()
}

fn handle_connection(mut stream: TcpStream, state: &AppState) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.trim().split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or("/");

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    if content_length > MAX_BODY_BYTES {
        send_error(&mut stream, 400, "上传文件过大（上限 32MB）");
        return;
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        send_response(&mut stream, 400, "application/json", b"{\"error\":\"bad body\"}");
        return;
    }
    let body_str = String::from_utf8_lossy(&body).to_string();

    if method == "OPTIONS" {
        send_response(&mut stream, 200, "text/plain", b"");
        return;
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            serve_static(&mut stream, &state.web_dir.join("index.html"), "text/html; charset=utf-8")
        }
        ("GET", "/styles.css") => {
            serve_static(&mut stream, &state.web_dir.join("styles.css"), "text/css; charset=utf-8")
        }
        ("GET", "/app.js") => {
            serve_static(&mut stream, &state.web_dir.join("app.js"), "application/javascript; charset=utf-8")
        }
        ("GET", "/api/health") => send_response(&mut stream, 200, "application/json", b"{\"status\":\"ok\"}"),
        ("GET", "/api/freesr/status") => {
            let fsr = state.freesr.lock().unwrap().clone();
            let source = state.freesr_source.lock().unwrap().clone();
            let cfg = SimConfig::default();
            match BattleSim::new(state.game_data.clone(), &fsr, cfg) {
                Ok(sim) => {
                    let report = sim.build_report();
                    let payload = serde_json::json!({
                        "source": source,
                        "ranks": current_ranks(&report),
                        "report": report,
                    });
                    let json = serde_json::to_vec(&payload).unwrap_or_default();
                    send_response(&mut stream, 200, "application/json", &json);
                }
                Err(e) => send_error(&mut stream, 500, &e),
            }
        }
        ("POST", "/api/freesr/import") => {
            handle_freesr_import(&mut stream, state, &body_str);
        }
        ("POST", "/api/freesr/reset") => {
            let req: FreesrResetReq = if body_str.trim().is_empty() {
                FreesrResetReq::default()
            } else {
                serde_json::from_str(&body_str).unwrap_or_default()
            };
            match load_freesr(&state.freesr_path) {
                Ok(fsr) => {
                    let mut cfg = req.config.unwrap_or_default();
                    cfg.rank_overrides.clear();
                    match BattleSim::new(state.game_data.clone(), &fsr, cfg) {
                        Ok(mut sim) => {
                            let src = state
                                .freesr_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("8-cost-freesr-data.json")
                                .to_string();
                            *state.freesr.lock().unwrap() = fsr;
                            *state.freesr_source.lock().unwrap() = src.clone();
                            *state.interactive.lock().unwrap() = None;
                            sim.run_auto();
                            let report = sim.build_report();
                            let payload = serde_json::json!({
                                "source": src,
                                "ranks": current_ranks(&report),
                                "report": report,
                            });
                            let json = serde_json::to_vec(&payload).unwrap_or_default();
                            send_response(&mut stream, 200, "application/json", &json);
                        }
                        Err(e) => send_error(&mut stream, 400, &e),
                    }
                }
                Err(e) => send_error(&mut stream, 500, &e),
            }
        }
        ("GET", "/api/default-config") => {
            let fsr = state.freesr.lock().unwrap().clone();
            let cfg = SimConfig::default();
            match BattleSim::new(state.game_data.clone(), &fsr, cfg) {
                Ok(sim) => {
                    let report = sim.build_report();
                    let json = serde_json::to_vec(&report).unwrap_or_default();
                    send_response(&mut stream, 200, "application/json", &json);
                }
                Err(e) => send_error(&mut stream, 500, &e),
            }
        }
        ("POST", "/api/simulate") => {
            let cfg: SimConfig = if body_str.trim().is_empty() {
                SimConfig::default()
            } else {
                match serde_json::from_str(&body_str) {
                    Ok(c) => c,
                    Err(e) => {
                        send_error(&mut stream, 400, &format!("Invalid config JSON: {}", e));
                        return;
                    }
                }
            };
            let fsr = state.freesr.lock().unwrap().clone();
            match BattleSim::new(state.game_data.clone(), &fsr, cfg) {
                Ok(mut sim) => {
                    sim.run_auto();
                    let report = sim.build_report();
                    let json = serde_json::to_vec(&report).unwrap_or_default();
                    send_response(&mut stream, 200, "application/json", &json);
                }
                Err(e) => send_error(&mut stream, 500, &e),
            }
        }
        ("POST", "/api/interactive/start") => {
            let cfg: SimConfig = if body_str.trim().is_empty() {
                SimConfig::default()
            } else {
                match serde_json::from_str(&body_str) {
                    Ok(c) => c,
                    Err(e) => {
                        send_error(&mut stream, 400, &format!("Invalid config JSON: {}", e));
                        return;
                    }
                }
            };
            let fsr = state.freesr.lock().unwrap().clone();
            match BattleSim::new(state.game_data.clone(), &fsr, cfg) {
                Ok(mut sim) => {
                    sim.advance_to_next_player_turn();
                    let report = sim.build_report();
                    *state.interactive.lock().unwrap() = Some(sim);
                    let json = serde_json::to_vec(&report).unwrap_or_default();
                    send_response(&mut stream, 200, "application/json", &json);
                }
                Err(e) => send_error(&mut stream, 500, &e),
            }
        }
        ("POST", "/api/interactive/act") => {
            let req: ActReq = match serde_json::from_str(&body_str) {
                Ok(r) => r,
                Err(e) => {
                    send_error(&mut stream, 400, &format!("Invalid act JSON: {}", e));
                    return;
                }
            };
            let mut guard = state.interactive.lock().unwrap();
            let sim = match guard.as_mut() {
                Some(s) => s,
                None => {
                    send_error(&mut stream, 400, "No active interactive session");
                    return;
                }
            };
            sim.push_history();
            if let Err(e) = sim.execute_player_action(req.choice) {
                sim.undo();
                send_error(&mut stream, 400, &e);
                return;
            }
            sim.advance_to_next_player_turn();
            let json = serde_json::to_vec(&sim.build_report()).unwrap_or_default();
            send_response(&mut stream, 200, "application/json", &json);
        }
        ("POST", "/api/interactive/ult") => {
            let req: UltReq = match serde_json::from_str(&body_str) {
                Ok(r) => r,
                Err(e) => {
                    send_error(&mut stream, 400, &format!("Invalid ult JSON: {}", e));
                    return;
                }
            };
            let mut guard = state.interactive.lock().unwrap();
            let sim = match guard.as_mut() {
                Some(s) => s,
                None => {
                    send_error(&mut stream, 400, "No active interactive session");
                    return;
                }
            };
            sim.push_history();
            if let Err(e) = sim.execute_ultimate(&req.char_id, req.target_ally.as_deref()) {
                sim.undo();
                send_error(&mut stream, 400, &e);
                return;
            }
            if sim.pending_actor.is_none() {
                sim.advance_to_next_player_turn();
            }
            let json = serde_json::to_vec(&sim.build_report()).unwrap_or_default();
            send_response(&mut stream, 200, "application/json", &json);
        }
        ("POST", "/api/interactive/undo") => {
            let mut guard = state.interactive.lock().unwrap();
            let sim = match guard.as_mut() {
                Some(s) => s,
                None => {
                    send_error(&mut stream, 400, "No active interactive session");
                    return;
                }
            };
            sim.undo();
            let json = serde_json::to_vec(&sim.build_report()).unwrap_or_default();
            send_response(&mut stream, 200, "application/json", &json);
        }
        ("POST", "/api/interactive/auto-rest") => {
            let mut guard = state.interactive.lock().unwrap();
            let sim = match guard.as_mut() {
                Some(s) => s,
                None => {
                    send_error(&mut stream, 400, "No active interactive session");
                    return;
                }
            };
            sim.push_history();
            sim.run_auto();
            let json = serde_json::to_vec(&sim.build_report()).unwrap_or_default();
            send_response(&mut stream, 200, "application/json", &json);
        }
        _ => send_response(&mut stream, 404, "application/json", b"{\"error\":\"not found\"}"),
    }
}

fn handle_freesr_import(stream: &mut TcpStream, state: &AppState, body_str: &str) {
    let val: serde_json::Value = match serde_json::from_str(body_str.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => {
            send_error(stream, 400, &format!("无效的 JSON 格式: {}", e));
            return;
        }
    };

    let (parsed_fsr, source_name, persist, raw_to_save, mut cfg) =
        if val.get("avatars").is_some() {
            // Direct raw freesr-data.json upload
            match parse_freesr_str(body_str) {
                Ok(fsr) => (
                    fsr,
                    "已导入 freesr-data.json".to_string(),
                    false,
                    Some(body_str.to_string()),
                    SimConfig::default(),
                ),
                Err(e) => {
                    send_error(stream, 400, &e);
                    return;
                }
            }
        } else {
            // Envelope: { filename?, raw_json? | data?, persist?, config? }
            let env: FreesrImportEnvelope = match serde_json::from_value(val) {
                Ok(e) => e,
                Err(e) => {
                    send_error(stream, 400, &format!("导入请求格式错误: {}", e));
                    return;
                }
            };
            let fname = env
                .filename
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "imported-freesr.json".to_string());
            let (fsr, save_text) = if let Some(raw_text) = env.raw_json {
                match parse_freesr_str(&raw_text) {
                    Ok(f) => (f, Some(raw_text)),
                    Err(e) => {
                        send_error(stream, 400, &e);
                        return;
                    }
                }
            } else if let Some(data_val) = env.data {
                let pretty = serde_json::to_string_pretty(&data_val).ok();
                match serde_json::from_value::<FreesrRoot>(data_val) {
                    Ok(f) => (f, pretty),
                    Err(e) => {
                        send_error(stream, 400, &format!("解析 freesr 数据失败: {}", e));
                        return;
                    }
                }
            } else {
                send_error(stream, 400, "缺少 freesr-data.json 内容（raw_json 或 data）");
                return;
            };
            (
                fsr,
                fname,
                env.persist,
                save_text,
                env.config.unwrap_or_default(),
            )
        };

    // Clear rank_overrides so the newly imported file's actual eidolons take effect immediately
    cfg.rank_overrides.clear();

    // Validate & build simulation with the imported freesr data
    let mut sim = match BattleSim::new(state.game_data.clone(), &parsed_fsr, cfg) {
        Ok(s) => s,
        Err(e) => {
            send_error(stream, 400, &e);
            return;
        }
    };

    let mut persisted = false;
    if persist {
        if let Some(txt) = raw_to_save {
            if let Err(e) = fs::write(&state.freesr_path, txt) {
                send_error(stream, 500, &format!("写入本地 freesr-data.json 失败: {}", e));
                return;
            }
            persisted = true;
        }
    }

    *state.freesr.lock().unwrap() = parsed_fsr;
    *state.freesr_source.lock().unwrap() = source_name.clone();
    *state.interactive.lock().unwrap() = None;

    sim.run_auto();
    let report = sim.build_report();
    let payload = serde_json::json!({
        "source": source_name,
        "persisted": persisted,
        "ranks": current_ranks(&report),
        "report": report,
    });
    let json = serde_json::to_vec(&payload).unwrap_or_default();
    send_response(stream, 200, "application/json", &json);
}

fn serve_static(stream: &mut TcpStream, file: &PathBuf, content_type: &str) {
    match fs::read(file) {
        Ok(bytes) => send_response(stream, 200, content_type, &bytes),
        Err(_) => send_response(stream, 404, "text/plain", b"File not found"),
    }
}

fn send_error(stream: &mut TcpStream, code: u16, msg: &str) {
    let payload = serde_json::json!({ "error": msg }).to_string();
    send_response(stream, code, "application/json", payload.as_bytes());
}

fn send_response(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n",
        status,
        status_text,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}
