#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod heltech_decoder;

use heltech_decoder::{TinyFrameDecoder, FrameType};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio_serial::{SerialPortBuilderExt, SerialStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tauri::{Emitter, Manager, State};
use serde::{Deserialize, Serialize};
use once_cell::sync::Lazy;
use tokio_util::sync::CancellationToken;

// 全局串口管理器
static SERIAL_MANAGER: Lazy<Arc<SerialManager>> = Lazy::new(|| {
    Arc::new(SerialManager::new())
});

// 前端数据结构
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RadarData {
    #[serde(rename = "type")]
    data_type: String,
    value: serde_json::Value,
    timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PhaseData {
    total: f32,
    breath: f32,
    heart: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DistanceData {
    flag: u32,
    range: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SerialPortInfo {
    port_name: String,
    port_type: String,
}

struct SerialManager {
    port: Arc<Mutex<Option<SerialStream>>>,
    cancellation_token: Arc<Mutex<CancellationToken>>,
    read_task: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
    decoder: Arc<Mutex<TinyFrameDecoder>>,
    current_config: Arc<Mutex<Option<SerialConfig>>>
}

#[derive(Clone)]
struct SerialConfig {
    port_name: String,
    baud_rate: u32,
}

impl SerialManager {
    fn new() -> Self {
        Self {
            port: Arc::new(Mutex::new(None)),
            cancellation_token: Arc::new(Mutex::new(CancellationToken::new())),
            read_task: Arc::new(Mutex::new(None)),
            decoder: Arc::new(Mutex::new(TinyFrameDecoder::new())),
            current_config: Arc::new(Mutex::new(None))
        }
    }

    async fn connect(&self, port_name: String, baud_rate: u32, app_handle: tauri::AppHandle) -> Result<String, String> {
        // 先断开现有连接
        self.disconnect(&app_handle).await?;

        println!("Connecting to {} at {} baud", port_name, baud_rate);

        // 配置串口
        let serial_port = tokio_serial::new(&port_name, baud_rate)
            .timeout(std::time::Duration::from_millis(100))
            .data_bits(tokio_serial::DataBits::Eight)
            .parity(tokio_serial::Parity::None)
            .stop_bits(tokio_serial::StopBits::One)
            .flow_control(tokio_serial::FlowControl::None)
            .open_native_async()
            .map_err(|e| format!("Failed to open port: {}", e))?;

        // 保存配置
        {
            let mut config_guard = self.current_config.lock().await;
            *config_guard = Some(SerialConfig { port_name: port_name.clone(), baud_rate });
        }

        // 保存串口
        {
            let mut port_guard = self.port.lock().await;
            *port_guard = Some(serial_port);
        }

        // 重置解码器
        {
            let mut decoder_guard = self.decoder.lock().await;
            decoder_guard.reset();
        }

        // 创建新的取消令牌
        let new_token = CancellationToken::new();
        let token_clone = new_token.clone();
        {
            let mut token_guard = self.cancellation_token.lock().await;
            *token_guard = new_token;
        }

        // 发送连接成功事件
        app_handle.emit("connection_status", serde_json::json!({
            "connected": true,
            "port": port_name,
            "baudRate": baud_rate
        })).unwrap();

        // 启动读取任务
        let port_clone = self.port.clone();
        let decoder_clone = self.decoder.clone();
        let app_handle_clone = app_handle.clone();

        let task = tokio::spawn(async move {
            Self::read_loop(port_clone, decoder_clone, app_handle_clone, token_clone).await;
        });

        // 保存任务句柄
        {
            let mut task_guard = self.read_task.lock().await;
            *task_guard = Some(task);
        }

        Ok(format!("Connected to {} at {} baud", port_name, baud_rate))
    }

    async fn read_loop(
        port: Arc<Mutex<Option<SerialStream>>>,
        decoder: Arc<Mutex<TinyFrameDecoder>>,
        app_handle: tauri::AppHandle,
        cancellation_token: CancellationToken,
    ) {
        let mut buffer = vec![0u8; 1024];
        let mut error_count = 0;
        const MAX_ERRORS: u32 = 10;

        println!("Starting serial read loop");

        loop {
            if cancellation_token.is_cancelled() {
                println!("Read loop cancelled");
                break;
            }

            let mut port_guard = port.lock().await;

            if let Some(ref mut serial_port) = *port_guard {
                tokio::select! {
                    _ = cancellation_token.cancelled() => {
                        println!("Received cancellation signal");
                        break;
                    }
                    result = serial_port.read(&mut buffer) => {
                        match result {
                            Ok(n) if n > 0 => {
                                // 重置错误计数
                                error_count = 0;
                                
                                // 处理接收到的每个字节
                                let mut decoder_guard = decoder.lock().await;
                                for i in 0..n {
                                    if let Some(frame) = decoder_guard.input_byte(buffer[i]) {
                                        // 解码成功，发送到前端
                                        Self::emit_frame_data(&frame, &app_handle);
                                    }
                                }
                            }
                            Ok(_) => {
                                // 没有数据，短暂休眠
                                drop(port_guard);
                                tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                            }
                            Err(e) => {
                                error_count += 1;
                                eprintln!("Serial read error ({}): {}", error_count, e);
                                
                                if error_count >= MAX_ERRORS {
                                    eprintln!("Too many errors, disconnecting");
                                    app_handle.emit("serial_error", format!("Too many read errors: {}", e)).unwrap();
                                    *port_guard = None;
                                    break;
                                }
                                
                                // 短暂等待后重试
                                drop(port_guard);
                                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                            }
                        }
                    }
                }
            } else {
                println!("Port is None, exiting read loop");
                break;
            }
        }

        println!("Serial read loop ended");
        app_handle.emit("connection_status", serde_json::json!({
            "connected": false
        })).unwrap();
    }

    fn emit_frame_data(frame: &FrameType, app_handle: &tauri::AppHandle) {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        match frame {
            FrameType::PhaseTest { total, breath, heart } => {
                // 发送相位数据
                let data = RadarData {
                    data_type: "phase".to_string(),
                    value: serde_json::json!(PhaseData {
                        total: *total,
                        breath: *breath,
                        heart: *heart,
                    }),
                    timestamp,
                };
                println!("Phase Data - Total: {:.3}, Breath: {:.3}, Heart: {:.3}", total, breath, heart);
                let _ = app_handle.emit("radar_data", data);
                let _ = app_handle.emit("breath_wave", *breath);
                let _ = app_handle.emit("heart_wave", *heart);
            }

            FrameType::BreathRate { rate } => {
                let data = RadarData {
                    data_type: "breath_rate".to_string(),
                    value: serde_json::json!(*rate),
                    timestamp,
                };
                let _ = app_handle.emit("radar_data", data);
                let _ = app_handle.emit("breath_rate", *rate);
            }

            FrameType::HeartRate { rate } => {
                let data = RadarData {
                    data_type: "heart_rate".to_string(),
                    value: serde_json::json!(*rate),
                    timestamp,
                };
                let _ = app_handle.emit("radar_data", data);
                let _ = app_handle.emit("heart_rate", *rate);
            }

            FrameType::TargetDistance { flag, range } => {
                let data = RadarData {
                    data_type: "distance".to_string(),
                    value: serde_json::json!(DistanceData {
                        flag: *flag,
                        range: *range,
                    }),
                    timestamp,
                };
                let _ = app_handle.emit("radar_data", data);
                let _ = app_handle.emit("distance", *range);

                // 发送目标检测状态
                let _ = app_handle.emit("target_detected", *flag > 0);
            }

            FrameType::Unknown { frame_type, data } => {
                println!("Unknown frame type: 0x{:04X}", frame_type);
                let _ = app_handle.emit("unknown_frame", serde_json::json!({
                    "frameType": format!("0x{:04X}", frame_type),
                    "data": data,
                    "timestamp": timestamp
                }));
            }
        }
    }

    async fn send_command(&self, command: Vec<u8>) -> Result<String, String> {
        let mut port_guard = self.port.lock().await;

        if let Some(ref mut port) = *port_guard {
            match tokio::time::timeout(
                std::time::Duration::from_secs(1),
                port.write_all(&command)
            ).await {
                Ok(Ok(_)) => {
                    port.flush().await.map_err(|e| format!("Failed to flush: {}", e))?;
                    Ok(format!("Command sent: {:?}", command))
                }
                Ok(Err(e)) => Err(format!("Failed to send: {}", e)),
                Err(_) => Err("Send timeout".to_string()),
            }
        } else {
            Err("Port not connected".to_string())
        }
    }

    async fn get_status(&self) -> serde_json::Value {
        let connected = self.port.lock().await.is_some();
        let config = self.current_config.lock().await.clone();

        serde_json::json!({
            "connected": connected,
            "port": config.as_ref().map(|c| &c.port_name),
            "baudRate": config.as_ref().map(|c| c.baud_rate),
        })
    }
    async fn cleanup(&self) {
        // 取消读取任务
        {
            let token_guard = self.cancellation_token.lock().await;
            token_guard.cancel();
        }

        // 等待任务结束
        {
            let mut task_guard = self.read_task.lock().await;
            if let Some(task) = task_guard.take() {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(1),
                    task
                ).await;
            }
        }

        // 关闭串口
        {
            let mut port_guard = self.port.lock().await;
            if let Some(mut port) = port_guard.take() {
                // 尝试发送关闭命令
                let _ = port.write_all(b"CLOSE\n").await;
                let _ = port.flush().await;
                tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            }
            *port_guard = None;
        }

        // 清空配置
        {
            let mut config_guard = self.current_config.lock().await;
            *config_guard = None;
        }

        // 重置解码器
        {
            let mut decoder_guard = self.decoder.lock().await;
            decoder_guard.reset();
        }
    }

    // disconnect 方法保持不变，用于正常的断开操作
    async fn disconnect(&self, app_handle: &tauri::AppHandle) -> Result<String, String> {
        println!("Disconnecting serial port...");

        // 调用内部清理
        self.cleanup().await;

        // 发送断开事件
        app_handle.emit("connection_status", serde_json::json!({
            "connected": false
        })).unwrap();

        Ok("Disconnected".to_string())
    }
}

// Tauri 命令
#[tauri::command]
async fn connect_serial(
    port_name: String,
    baud_rate: u32,
    app_handle: tauri::AppHandle,
) -> Result<String, String> {
    SERIAL_MANAGER.connect(port_name, baud_rate, app_handle).await
}

#[tauri::command]
async fn disconnect_serial(app_handle: tauri::AppHandle) -> Result<String, String> {
    SERIAL_MANAGER.disconnect(&app_handle).await
}

#[tauri::command]
async fn send_command(command: Vec<u8>) -> Result<String, String> {
    SERIAL_MANAGER.send_command(command).await
}

#[tauri::command]
async fn list_serial_ports() -> Result<Vec<SerialPortInfo>, String> {
    tokio_serial::available_ports()
        .map(|ports| {
            ports.into_iter().map(|p| {
                let port_type = match p.port_type {
                    tokio_serial::SerialPortType::UsbPort(_) => "USB".to_string(),
                    tokio_serial::SerialPortType::BluetoothPort => "Bluetooth".to_string(),
                    tokio_serial::SerialPortType::PciPort => "PCI".to_string(),
                    _ => "Unknown".to_string(),
                };
                SerialPortInfo {
                    port_name: p.port_name,
                    port_type,
                }
            }).collect()
        })
        .map_err(|e| format!("Failed to list ports: {}", e))
}

#[tauri::command]
async fn get_serial_status() -> Result<serde_json::Value, String> {
    Ok(SERIAL_MANAGER.get_status().await)
}

// 清理函数
async fn cleanup_on_exit() {
    println!("Performing cleanup...");
    SERIAL_MANAGER.cleanup().await;
    println!("Cleanup completed");
}

pub fn run() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _guard = runtime.enter();
    let runtime_copied = runtime.handle().clone();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            connect_serial,
            disconnect_serial,
            send_command,
            list_serial_ports,
            get_serial_status,
        ])
        .setup(|app| {
            let handle = app.handle();

            // 监听窗口关闭事件
            let window = app.get_window("main").unwrap();
            let handle_clone = handle.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    // 在关闭时执行清理
                    let handle = handle_clone.clone();
                    runtime_copied.block_on(async move {
                        println!("Window closing, performing cleanup...");
                        let _ = SERIAL_MANAGER.disconnect(&handle).await;
                    });
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    // 应用退出时的最终清理（不需要 AppHandle）
    runtime.block_on(async {
        SERIAL_MANAGER.cleanup().await;
    });
    runtime.shutdown_timeout(std::time::Duration::from_secs(1));
}