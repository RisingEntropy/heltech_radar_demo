use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub enum FrameType {
    PhaseTest { total: f32, breath: f32, heart: f32 },      // 0x0A13
    BreathRate { rate: f32 },                               // 0x0A14
    HeartRate { rate: f32 },                                // 0x0A15
    TargetDistance { flag: u32, range: f32 },               // 0x0A16
    Unknown { frame_type: u16, data: Vec<u8> },
}

pub struct TinyFrameDecoder {
    buffer: VecDeque<u8>,
    state: DecodeState,
}

#[derive(Debug)]
enum DecodeState {
    WaitingForSOF,
    ReadingHeader,
    ReadingData { header: FrameHeader },
}

#[derive(Debug)]
struct FrameHeader {
    id: u16,
    len: u16,
    frame_type: u16,
    head_checksum: u8,
}

impl TinyFrameDecoder {
    pub fn new() -> Self {
        Self {
            buffer: VecDeque::with_capacity(256),
            state: DecodeState::WaitingForSOF,
        }
    }

    /// 输入一个字节，如果解码出完整的帧则返回Some(FrameType)，否则返回None
    /// 如果checksum验证失败，清空缓冲区并返回None
    pub fn input_byte(&mut self, byte: u8) -> Option<FrameType> {
        self.buffer.push_back(byte);
        self.process_buffer()
    }

    fn process_buffer(&mut self) -> Option<FrameType> {
        match &self.state {
            DecodeState::WaitingForSOF => {
                // 查找起始帧标志 0x01
                while let Some(&front) = self.buffer.front() {
                    if front == 0x01 {
                        self.state = DecodeState::ReadingHeader;
                        return None;
                    } else {
                        self.buffer.pop_front();
                    }
                }
                None
            }

            DecodeState::ReadingHeader => {
                // 需要至少8个字节来读取完整的头部（SOF + ID + LEN + TYPE + HEAD_CKSUM）
                if self.buffer.len() < 8 {
                    return None;
                }

                // 读取头部数据
                let header_bytes: Vec<u8> = self.buffer.iter().take(8).copied().collect();

                let id = u16::from_be_bytes([header_bytes[1], header_bytes[2]]);
                let len = u16::from_be_bytes([header_bytes[3], header_bytes[4]]);
                let frame_type = u16::from_be_bytes([header_bytes[5], header_bytes[6]]);
                let head_checksum = header_bytes[7];

                // 验证头部校验和
                let calculated_checksum = Self::calculate_checksum(&header_bytes[0..7]);
                if calculated_checksum != head_checksum {
                    // 校验和错误，清空缓冲区，重置状态
                    self.buffer.clear();
                    self.state = DecodeState::WaitingForSOF;
                    return None;
                }

                let header = FrameHeader {
                    id,
                    len,
                    frame_type,
                    head_checksum,
                };

                self.state = DecodeState::ReadingData { header };
                None
            }

            DecodeState::ReadingData { header } => {
                let total_frame_size = 8 + header.len as usize + 1; // 头部 + 数据 + 数据校验和

                if self.buffer.len() < total_frame_size {
                    return None; // 数据还不完整
                }

                // 提取数据部分
                let data_start = 8;
                let data_end = data_start + header.len as usize;
                let data: Vec<u8> = self.buffer.iter()
                    .skip(data_start)
                    .take(header.len as usize)
                    .copied()
                    .collect();

                // 获取数据校验和
                let data_checksum = self.buffer[data_end];

                // 验证数据校验和
                let calculated_data_checksum = Self::calculate_checksum(&data);
                if calculated_data_checksum != data_checksum {
                    // 数据校验和错误，清空缓冲区，重置状态
                    self.buffer.clear();
                    self.state = DecodeState::WaitingForSOF;
                    return None;
                }

                // 解析帧类型并返回
                let frame_type_result = self.parse_frame_type(header.frame_type, &data);

                // 从缓冲区移除已处理的帧
                for _ in 0..total_frame_size {
                    self.buffer.pop_front();
                }

                self.state = DecodeState::WaitingForSOF;

                Some(frame_type_result)
            }
        }
    }

    /// 计算校验和（XOR所有字节然后取反）
    fn calculate_checksum(data: &[u8]) -> u8 {
        let mut ret: u8 = 0;
        for &byte in data {
            ret ^= byte;
        }
        !ret
    }

    /// 清空缓冲区并重置状态
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.state = DecodeState::WaitingForSOF;
    }

    /// 解析具体的帧类型
    fn parse_frame_type(&self, frame_type: u16, data: &[u8]) -> FrameType {
        match frame_type {
            0x0A13 => {
                // 相位测试结果（3个float）
                if data.len() == 12 {
                    let total = Self::bytes_to_float(&data[0..4]);
                    let breath = Self::bytes_to_float(&data[4..8]);
                    let heart = Self::bytes_to_float(&data[8..12]);
                    FrameType::PhaseTest { total, breath, heart }
                } else {
                    FrameType::Unknown { frame_type, data: data.to_vec() }
                }
            }
            0x0A14 => {
                // 呼吸率
                if data.len() == 4 {
                    let rate = Self::bytes_to_float(&data[0..4]);
                    FrameType::BreathRate { rate }
                } else {
                    FrameType::Unknown { frame_type, data: data.to_vec() }
                }
            }
            0x0A15 => {
                // 心率
                if data.len() == 4 {
                    let rate = Self::bytes_to_float(&data[0..4]);
                    FrameType::HeartRate { rate }
                } else {
                    FrameType::Unknown { frame_type, data: data.to_vec() }
                }
            }
            0x0A16 => {
                if data.len() < 4 {
                    return FrameType::Unknown { frame_type, data: data.to_vec() };
                }

                let flag = u32::from_le_bytes([
                    data[0], data[1], data[2], data[3]
                ]);

                if data.len() == 4{
                    if flag==1{
                        // flag is 1 means there is a target and should report distance, but no distance data
                        // report unknown
                        FrameType::Unknown { frame_type, data: data.to_vec()}
                    }else{
                        FrameType::TargetDistance { flag, range: 0.0}
                    }
                }else if data.len() == 8 {
                    if flag == 0{
                        return FrameType::Unknown { frame_type, data: data.to_vec()};
                    }
                    let range = Self::bytes_to_float(&data[4..8]);
                    FrameType::TargetDistance { flag, range }
                } else {
                    FrameType::Unknown { frame_type, data: data.to_vec() }
                }
            }
            _ => {
                FrameType::Unknown { frame_type, data: data.to_vec() }
            }
        }
    }

    /// 将4个字节转换为float（小端序）
    fn bytes_to_float(bytes: &[u8]) -> f32 {
        if bytes.len() != 4 {
            return 0.0;
        }
        let bytes_array: [u8; 4] = [bytes[0], bytes[1], bytes[2], bytes[3]];
        f32::from_le_bytes(bytes_array)
    }
}