<template>
  <div class="radar-monitor">
    <!-- 头部 -->
    <div class="header">
      <h1>
        <span class="radar-icon">📡</span>
        毫米波雷达生命体征监测系统
      </h1>
      <div class="connection-status" :class="{ connected: isConnected }">
        <div class="status-dot"></div>
        <span>{{ connectionStatusText }}</span>
      </div>
    </div>

    <!-- 串口连接控制面板 -->
    <div class="connection-panel">
      <div class="panel-content">
        <div class="control-group">
          <label>串口选择</label>
          <select v-model="selectedPort" :disabled="isConnected" class="port-select">
            <option value="" disabled>请选择串口</option>
            <option v-for="port in availablePorts" :key="port.portName" :value="port.portName">
              {{ port.portName }} ({{ port.portType }})
            </option>
          </select>
        </div>

        <div class="control-group">
          <button
              @click="toggleConnection"
              :class="['connect-btn', { connected: isConnected }]"
              :disabled="!selectedPort && !isConnected"
          >
            <span v-if="isConnecting">连接中...</span>
            <span v-else>{{ isConnected ? '断开连接' : '连接设备' }}</span>
          </button>
        </div>

        <div class="control-group">
          <button @click="refreshPorts" class="refresh-btn" :disabled="isConnected">
            🔄 刷新串口
          </button>
        </div>

        <div class="control-info">
          <span class="info-label">波特率:</span>
          <span class="info-value">1382400</span>
        </div>
      </div>

      <!-- 错误提示 -->
      <div v-if="errorMessage" class="error-message">
        ⚠️ {{ errorMessage }}
      </div>
    </div>

    <!-- 参数卡片区域 -->
    <div class="metrics-container">
      <div class="metric-card breath-card">
        <div class="metric-icon">
          <svg viewBox="0 0 24 24" fill="currentColor">
            <path d="M3 12c0-1.1.9-2 2-2s2 .9 2 2-.9 2-2 2-2-.9-2-2m3.84-6.93c1.15.63 2.12 1.53 2.8 2.61l1.5-1.5C9.95 4.99 8.46 4.19 6.84 3.56l-.68 1.51M5 20v-2c1.85 0 3.54-.72 4.8-1.89l-1.41-1.41C7.54 15.54 6.35 16 5 16v2m7-8c0-1.1.9-2 2-2s2 .9 2 2-.9 2-2 2-2-.9-2-2m5.84-6.93l-.68-1.51c-1.62.63-3.11 1.43-4.3 2.62l1.5 1.5c.68-1.08 1.65-1.98 2.8-2.61M19 16c-1.35 0-2.54-.46-3.39-1.3l-1.41 1.41C15.46 17.28 17.15 18 19 18v-2"/>
          </svg>
        </div>
        <div class="metric-info">
          <div class="metric-label">呼吸频率</div>
          <div class="metric-value">
            <span class="value-number">{{ breathRate.toFixed(1) }}</span>
            <span class="value-unit">次/分</span>
          </div>
        </div>
        <div class="metric-trend" :class="breathTrend">
          <span v-if="breathTrend === 'up'">↑</span>
          <span v-else-if="breathTrend === 'down'">↓</span>
          <span v-else>→</span>
        </div>
      </div>

      <div class="metric-card heart-card">
        <div class="metric-icon">
          <svg viewBox="0 0 24 24" fill="currentColor">
            <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/>
          </svg>
        </div>
        <div class="metric-info">
          <div class="metric-label">心率</div>
          <div class="metric-value">
            <span class="value-number">{{ heartRate.toFixed(0) }}</span>
            <span class="value-unit">bpm</span>
          </div>
        </div>
        <div class="metric-trend" :class="heartTrend">
          <span v-if="heartTrend === 'up'">↑</span>
          <span v-else-if="heartTrend === 'down'">↓</span>
          <span v-else>→</span>
        </div>
      </div>

      <div class="metric-card distance-card">
        <div class="metric-icon">
          <svg viewBox="0 0 24 24" fill="currentColor">
            <path d="M6.5 8.11c-.96-.79-2.48-.35-2.48 1.04 0 .8.5 1.53 1.26 1.82l6.05 2.35c.96.37 2.04 0 2.72-.64l8.95-8.39v2.59l-8.31 7.81c-1.54 1.45-3.7 1.95-5.73 1.3l-5.48-1.74"/>
          </svg>
        </div>
        <div class="metric-info">
          <div class="metric-label">检测距离</div>
          <div class="metric-value">
            <span class="value-number">{{ distance.toFixed(2) }}</span>
            <span class="value-unit">m</span>
          </div>
        </div>
        <div v-if="targetDetected" class="target-indicator">
          目标检测
        </div>
      </div>
    </div>

    <!-- 波形图区域 -->
    <div class="charts-container">
      <div class="chart-card">
        <div class="chart-header">
          <h3>
            <span class="chart-icon">📊</span>
            呼吸波形
          </h3>
          <div class="chart-controls">
            <button @click="clearBreathData" class="btn-clear">清除</button>
            <span class="data-count">{{ breathWaveData.length }} 点</span>
          </div>
        </div>
        <div class="chart-wrapper">
          <canvas ref="breathChartRef"></canvas>
        </div>
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>
            <span class="chart-icon">💓</span>
            心率波形
          </h3>
          <div class="chart-controls">
            <button @click="clearHeartData" class="btn-clear">清除</button>
            <span class="data-count">{{ heartWaveData.length }} 点</span>
          </div>
        </div>
        <div class="chart-wrapper">
          <canvas ref="heartChartRef"></canvas>
        </div>
      </div>
    </div>

    <!-- 状态栏 -->
    <div class="status-bar">
      <div class="status-item">
        <span class="status-label">最后更新:</span>
        <span class="status-value">{{ lastUpdateTime }}</span>
      </div>
      <div class="status-item">
        <span class="status-label">数据质量:</span>
        <span class="status-value quality" :class="dataQuality">{{ dataQualityText }}</span>
      </div>
      <div class="status-item">
        <span class="status-label">数据包:</span>
        <span class="status-value">{{ packetCount }}</span>
      </div>
    </div>
  </div>
</template>
<script setup>
import { ref, onMounted, onUnmounted, computed, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import Chart from 'chart.js/auto'

// 固定波特率
const BAUD_RATE = 1382400

// 串口连接状态
const availablePorts = ref([])
const selectedPort = ref('')
const isConnected = ref(false)
const isConnecting = ref(false)
const errorMessage = ref('')

// 状态数据 - 这些数据直接更新，不受图表影响
const breathRate = ref(0)
const heartRate = ref(0)
const distance = ref(0)
const targetDetected = ref(false)
const lastUpdateTime = ref('--')
const dataQuality = ref('good')
const packetCount = ref(0)

// 趋势跟踪
const breathTrend = ref('stable')
const heartTrend = ref('stable')
const previousBreathRate = ref(0)
const previousHeartRate = ref(0)

// 波形数据缓冲区
const MAX_POINTS = 200
const breathWaveData = ref([])
const heartWaveData = ref([])

// 图表更新控制
let breathChartUpdatePending = false
let heartChartUpdatePending = false
let chartUpdateTimer = null

// 图表引用
const breathChartRef = ref(null)
const heartChartRef = ref(null)
let breathChart = null
let heartChart = null

// 事件监听器数组
const unlisteners = []

// 计算属性
const connectionStatusText = computed(() => {
  if (isConnecting.value) return '正在连接...'
  if (isConnected.value && selectedPort.value) {
    return `已连接: ${selectedPort.value}`
  }
  return '设备未连接'
})

const dataQualityText = computed(() => {
  switch(dataQuality.value) {
    case 'good': return '优秀'
    case 'medium': return '良好'
    case 'poor': return '较差'
    default: return '未知'
  }
})

// 初始化图表 - 优化配置
const initCharts = () => {
  // 呼吸波形图表
  const breathCtx = breathChartRef.value?.getContext('2d')
  if (breathCtx) {
    breathChart = new Chart(breathCtx, {
      type: 'line',
      data: {
        labels: Array(MAX_POINTS).fill(''),
        datasets: [{
          label: '呼吸波形',
          data: [],
          borderColor: 'rgb(59, 130, 246)',
          backgroundColor: 'rgba(59, 130, 246, 0.1)',
          borderWidth: 2,
          tension: 0.4,
          pointRadius: 0,
          pointHoverRadius: 0,  // 禁用hover以提升性能
          pointHitRadius: 0,
          fill: true
        }]
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,  // 完全禁用动画
        interaction: {
          mode: 'none'  // 禁用交互以提升性能
        },
        plugins: {
          legend: { display: false },
          tooltip: { enabled: false }  // 禁用tooltip
        },
        scales: {
          x: { display: false },
          y: {
            display: true,
            grid: { color: 'rgba(0, 0, 0, 0.05)' },
            ticks: { color: '#666' }
          }
        }
      }
    })
  }

  // 心率波形图表
  const heartCtx = heartChartRef.value?.getContext('2d')
  if (heartCtx) {
    heartChart = new Chart(heartCtx, {
      type: 'line',
      data: {
        labels: Array(MAX_POINTS).fill(''),
        datasets: [{
          label: '心率波形',
          data: [],
          borderColor: 'rgb(239, 68, 68)',
          backgroundColor: 'rgba(239, 68, 68, 0.1)',
          borderWidth: 2,
          tension: 0.4,
          pointRadius: 0,
          pointHoverRadius: 0,
          pointHitRadius: 0,
          fill: true
        }]
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,
        interaction: {
          mode: 'none'
        },
        plugins: {
          legend: { display: false },
          tooltip: { enabled: false }
        },
        scales: {
          x: { display: false },
          y: {
            display: true,
            grid: { color: 'rgba(0, 0, 0, 0.05)' },
            ticks: { color: '#666' }
          }
        }
      }
    })
  }
}

// 批量更新图表 - 使用 requestAnimationFrame
const scheduleChartUpdate = (chartType) => {
  if (chartType === 'breath' && !breathChartUpdatePending) {
    breathChartUpdatePending = true
    requestAnimationFrame(() => {
      if (breathChart && breathWaveData.value.length > 0) {
        breathChart.data.datasets[0].data = [...breathWaveData.value]
        breathChart.update('none')
      }
      breathChartUpdatePending = false
    })
  } else if (chartType === 'heart' && !heartChartUpdatePending) {
    heartChartUpdatePending = true
    requestAnimationFrame(() => {
      if (heartChart && heartWaveData.value.length > 0) {
        heartChart.data.datasets[0].data = [...heartWaveData.value]
        heartChart.update('none')
      }
      heartChartUpdatePending = false
    })
  }
}

// 添加波形数据点 - 只更新数据，不立即更新图表
const addBreathWavePoint = (value) => {
  breathWaveData.value.push(value)
  if (breathWaveData.value.length > MAX_POINTS) {
    breathWaveData.value.shift()
  }
  // 不立即更新图表，而是标记需要更新
  scheduleChartUpdate('breath')
}

const addHeartWavePoint = (value) => {
  heartWaveData.value.push(value)
  if (heartWaveData.value.length > MAX_POINTS) {
    heartWaveData.value.shift()
  }
  // 不立即更新图表，而是标记需要更新
  scheduleChartUpdate('heart')
}

// 定时批量更新图表
const startChartUpdateTimer = () => {
  // 每100ms检查并更新一次图表
  chartUpdateTimer = setInterval(() => {
    scheduleChartUpdate('breath')
    scheduleChartUpdate('heart')
  }, 100)
}

// 更新趋势 - 保持原有逻辑
const updateTrends = () => {
  // 呼吸趋势
  if (breathRate.value > previousBreathRate.value + 0.5) {
    breathTrend.value = 'up'
  } else if (breathRate.value < previousBreathRate.value - 0.5) {
    breathTrend.value = 'down'
  } else {
    breathTrend.value = 'stable'
  }
  previousBreathRate.value = breathRate.value

  // 心率趋势
  if (heartRate.value > previousHeartRate.value + 2) {
    heartTrend.value = 'up'
  } else if (heartRate.value < previousHeartRate.value - 2) {
    heartTrend.value = 'down'
  } else {
    heartTrend.value = 'stable'
  }
  previousHeartRate.value = heartRate.value
}

// 更新时间戳
const updateTimestamp = () => {
  const now = new Date()
  lastUpdateTime.value = now.toLocaleTimeString('zh-CN')
}

// 清除数据
const clearBreathData = () => {
  breathWaveData.value = []
  if (breathChart) {
    breathChart.data.datasets[0].data = []
    breathChart.update()
  }
}

const clearHeartData = () => {
  heartWaveData.value = []
  if (heartChart) {
    heartChart.data.datasets[0].data = []
    heartChart.update()
  }
}

// 刷新串口列表
const refreshPorts = async () => {
  try {
    errorMessage.value = ''
    availablePorts.value = await invoke('list_serial_ports')
    if (availablePorts.value.length > 0 && !selectedPort.value) {
      selectedPort.value = availablePorts.value[0].portName
    }
  } catch (error) {
    console.error('Failed to list ports:', error)
    errorMessage.value = `获取串口列表失败: ${error}`
  }
}

// 连接/断开串口
const toggleConnection = async () => {
  errorMessage.value = ''

  try {
    if (isConnected.value) {
      await invoke('disconnect_serial')
    } else {
      if (!selectedPort.value) {
        errorMessage.value = '请选择串口'
        return
      }

      isConnecting.value = true
      await invoke('connect_serial', {
        portName: selectedPort.value,
        baudRate: BAUD_RATE
      })
    }
  } catch (error) {
    console.error('Connection error:', error)
    errorMessage.value = `连接错误: ${error}`
  } finally {
    isConnecting.value = false
  }
}

// 设置事件监听器
const setupEventListeners = async () => {
  try {
    // 连接状态
    unlisteners.push(await listen('connection_status', (event) => {
      isConnected.value = event.payload.connected
      if (!event.payload.connected) {
        errorMessage.value = ''
      }
    }))

    // 雷达数据（综合）
    unlisteners.push(await listen('radar_data', (event) => {
      packetCount.value++
      updateTimestamp()

      const { dataType, value } = event.payload

      if (dataType === 'phase') {
        // 相位数据包含波形信息 - 只更新数据，不立即更新图表
        if (value.breath !== undefined) {
          breathWaveData.value.push(value.breath)
          if (breathWaveData.value.length > MAX_POINTS) {
            breathWaveData.value.shift()
          }
        }
        if (value.heart !== undefined) {
          heartWaveData.value.push(value.heart)
          if (heartWaveData.value.length > MAX_POINTS) {
            heartWaveData.value.shift()
          }
        }
      }
    }))

    // 呼吸率 - 直接更新，不受图表影响
    unlisteners.push(await listen('breath_rate', (event) => {
      // 使用 setTimeout 0 确保在下一个事件循环中更新
      setTimeout(() => {
        breathRate.value = event.payload
        updateTrends()
        updateTimestamp()
        console.log("Breath Rate:", breathRate.value)
      }, 0)
    }))

    // 心率 - 直接更新，不受图表影响
    unlisteners.push(await listen('heart_rate', (event) => {
      setTimeout(() => {
        heartRate.value = event.payload
        updateTrends()
        updateTimestamp()
      }, 0)
    }))

    // 距离
    unlisteners.push(await listen('distance', (event) => {
      setTimeout(() => {
        distance.value = event.payload
        updateTimestamp()
      }, 0)
    }))

    // 目标检测
    unlisteners.push(await listen('target_detected', (event) => {
      targetDetected.value = event.payload
    }))

    // 呼吸波形 - 只更新数据缓冲
    unlisteners.push(await listen('breath_wave', (event) => {
      breathWaveData.value.push(event.payload)
      if (breathWaveData.value.length > MAX_POINTS) {
        breathWaveData.value.shift()
      }
    }))

    // 心率波形 - 只更新数据缓冲
    unlisteners.push(await listen('heart_wave', (event) => {
      heartWaveData.value.push(event.payload)
      if (heartWaveData.value.length > MAX_POINTS) {
        heartWaveData.value.shift()
      }
    }))

    // 串口错误
    unlisteners.push(await listen('serial_error', (event) => {
      console.error('Serial error:', event.payload)
      errorMessage.value = `串口错误: ${event.payload}`
      isConnected.value = false
    }))

    // 未知帧（调试）
    unlisteners.push(await listen('unknown_frame', (event) => {
      console.warn('Unknown frame:', event.payload)
    }))

  } catch (error) {
    console.error('Failed to setup event listeners:', error)
    errorMessage.value = `设置事件监听失败: ${error}`
  }
}

// 生命周期
onMounted(async () => {
  await nextTick()
  initCharts()
  await setupEventListeners()
  await refreshPorts()

  // 启动图表定时更新
  startChartUpdateTimer()
})

onUnmounted(() => {
  // 清理定时器
  if (chartUpdateTimer) {
    clearInterval(chartUpdateTimer)
  }

  // 清理事件监听器
  unlisteners.forEach(unlisten => unlisten())

  // 销毁图表
  if (breathChart) breathChart.destroy()
  if (heartChart) heartChart.destroy()
})
</script>

<style scoped>
.radar-monitor {
  min-height: 100vh;
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
  padding: 20px;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei', sans-serif;
}

/* 头部样式 */
.header {
  text-align: center;
  color: white;
  margin-bottom: 20px;
  padding: 25px;
  background: rgba(255, 255, 255, 0.1);
  backdrop-filter: blur(10px);
  border-radius: 20px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.1);
}

.header h1 {
  font-size: 2.2em;
  font-weight: 600;
  margin-bottom: 15px;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
}

.radar-icon {
  font-size: 1.2em;
  animation: rotate 3s linear infinite;
}

@keyframes rotate {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.connection-status {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  padding: 10px 20px;
  background: rgba(255, 255, 255, 0.2);
  border-radius: 25px;
  font-size: 0.95em;
  transition: all 0.3s ease;
}

.connection-status.connected .status-dot {
  background: #4ade80;
  animation: pulse 2s infinite;
}

.status-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #ef4444;
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.6;
    transform: scale(1.2);
  }
}

/* 连接面板 */
.connection-panel {
  max-width: 1200px;
  margin: 0 auto 30px;
  padding: 20px;
  background: white;
  border-radius: 20px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.1);
}

.panel-content {
  display: flex;
  gap: 20px;
  align-items: flex-end;
  flex-wrap: wrap;
}

.control-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.control-group label {
  font-size: 0.9em;
  color: #666;
  font-weight: 500;
}

.port-select {
  padding: 10px 15px;
  border: 1px solid #ddd;
  border-radius: 10px;
  background: white;
  font-size: 14px;
  min-width: 200px;
  transition: all 0.3s;
}

.port-select:hover:not(:disabled) {
  border-color: #667eea;
}

.port-select:disabled {
  background: #f5f5f5;
  cursor: not-allowed;
}

.connect-btn {
  padding: 10px 30px;
  border: none;
  border-radius: 10px;
  background: linear-gradient(135deg, #667eea, #764ba2);
  color: white;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.3s;
  min-width: 120px;
}

.connect-btn.connected {
  background: linear-gradient(135deg, #ef4444, #dc2626);
}

.connect-btn:hover:not(:disabled) {
  transform: translateY(-2px);
  box-shadow: 0 5px 15px rgba(0, 0, 0, 0.2);
}

.connect-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.refresh-btn {
  padding: 10px 20px;
  border: 1px solid #ddd;
  border-radius: 10px;
  background: white;
  cursor: pointer;
  transition: all 0.3s;
}

.refresh-btn:hover:not(:disabled) {
  background: #f5f5f5;
  border-color: #667eea;
}

.refresh-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.control-info {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 20px;
  background: #f5f5f5;
  border-radius: 10px;
  margin-left: auto;
}

.info-label {
  font-size: 0.9em;
  color: #666;
  font-weight: 500;
}

.info-value {
  font-size: 1em;
  color: #333;
  font-weight: 600;
}

.error-message {
  margin-top: 15px;
  padding: 12px 20px;
  background: #fee2e2;
  color: #dc2626;
  border-radius: 10px;
  font-size: 0.9em;
}

/* 指标卡片 */
.metrics-container {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  gap: 20px;
  margin-bottom: 30px;
  max-width: 1200px;
  margin-left: auto;
  margin-right: auto;
}

.metric-card {
  background: white;
  border-radius: 20px;
  padding: 25px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.1);
  display: flex;
  align-items: center;
  gap: 20px;
  position: relative;
  overflow: hidden;
  transition: all 0.3s ease;
}

.metric-card:hover {
  transform: translateY(-5px);
  box-shadow: 0 15px 40px rgba(0, 0, 0, 0.15);
}

.metric-card::before {
  content: '';
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 4px;
  background: linear-gradient(90deg, var(--card-color), var(--card-color-light));
}

.breath-card {
  --card-color: #3b82f6;
  --card-color-light: #60a5fa;
}

.heart-card {
  --card-color: #ef4444;
  --card-color-light: #f87171;
}

.distance-card {
  --card-color: #10b981;
  --card-color-light: #34d399;
}

.metric-icon {
  width: 60px;
  height: 60px;
  border-radius: 15px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(135deg, var(--card-color), var(--card-color-light));
  flex-shrink: 0;
}

.metric-icon svg {
  width: 32px;
  height: 32px;
  color: white;
}

.metric-info {
  flex: 1;
}

.metric-label {
  font-size: 0.95em;
  color: #666;
  margin-bottom: 8px;
  font-weight: 500;
}

.metric-value {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.value-number {
  font-size: 2.2em;
  font-weight: bold;
  color: #333;
}

.value-unit {
  font-size: 1em;
  color: #999;
}

.metric-trend {
  font-size: 1.5em;
  font-weight: bold;
  padding: 0 10px;
}

.metric-trend.up {
  color: #ef4444;
}

.metric-trend.down {
  color: #3b82f6;
}

.metric-trend.stable {
  color: #10b981;
}

.target-indicator {
  position: absolute;
  top: 15px;
  right: 15px;
  padding: 5px 12px;
  background: #10b981;
  color: white;
  border-radius: 15px;
  font-size: 0.8em;
  font-weight: 500;
}

/* 图表容器 */
.charts-container {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(500px, 1fr));
  gap: 20px;
  max-width: 1200px;
  margin: 0 auto 30px;
}

.chart-card {
  background: white;
  border-radius: 20px;
  padding: 25px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.1);
}

.chart-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}

.chart-header h3 {
  font-size: 1.2em;
  font-weight: 600;
  color: #333;
  display: flex;
  align-items: center;
  gap: 10px;
}

.chart-icon {
  font-size: 1.2em;
}

.chart-controls {
  display: flex;
  align-items: center;
  gap: 15px;
}

.btn-clear {
  padding: 6px 16px;
  background: #f3f4f6;
  border: none;
  border-radius: 8px;
  color: #666;
  font-size: 0.9em;
  cursor: pointer;
  transition: all 0.3s ease;
}

.btn-clear:hover {
  background: #e5e7eb;
  color: #333;
}

.data-count {
  font-size: 0.85em;
  color: #999;
  padding: 6px 12px;
  background: #f9fafb;
  border-radius: 8px;
}

.chart-wrapper {
  position: relative;
  height: 250px;
}

/* 状态栏 */
.status-bar {
  max-width: 1200px;
  margin: 0 auto;
  padding: 20px;
  background: rgba(255, 255, 255, 0.1);
  backdrop-filter: blur(10px);
  border-radius: 15px;
  display: flex;
  justify-content: center;
  gap: 40px;
  color: white;
}

.status-item {
  display: flex;
  align-items: center;
  gap: 10px;
}

.status-label {
  font-size: 0.9em;
  opacity: 0.9;
}

.status-value {
  font-weight: 600;
}

.status-value.quality.good {
  color: #4ade80;
}

.status-value.quality.medium {
  color: #fbbf24;
}

.status-value.quality.poor {
  color: #f87171;
}

/* 响应式设计 */
@media (max-width: 768px) {
  .header h1 {
    font-size: 1.5em;
  }

  .panel-content {
    flex-direction: column;
    align-items: stretch;
  }

  .control-group {
    width: 100%;
  }

  .control-info {
    margin-left: 0;
    margin-top: 10px;
  }

  .metrics-container {
    grid-template-columns: 1fr;
  }

  .charts-container {
    grid-template-columns: 1fr;
  }

  .chart-wrapper {
    height: 200px;
  }

  .status-bar {
    flex-direction: column;
    gap: 15px;
    align-items: center;
  }
}
</style>