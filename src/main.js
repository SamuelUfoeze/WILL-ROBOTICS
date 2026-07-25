import { RobotEye, EyeState } from './eye.js';

const { invoke } = window.__TAURI__ ? window.__TAURI__.core : {};

const eye = new RobotEye('eye-svg', true);

let listening = false;
let onlineMode = false;
let proMode = false;
let bleConnected = false;
let bleDevices = [];

const talkBtn = document.getElementById('talk-btn');
const conversation = document.getElementById('conversation');
const settingsBtn = document.getElementById('settings-btn');
const settingsPanel = document.getElementById('settings-panel');
const settingsClose = document.getElementById('settings-close');
const proToggle = document.getElementById('pro-mode-toggle');
const onlineToggle = document.getElementById('online-mode-toggle');
const faceToggle = document.getElementById('face-toggle');
const conversationLogToggle = document.getElementById('conversation-log-toggle');
const deleteDataBtn = document.getElementById('delete-data-btn');
const strictFilterToggle = document.getElementById('strict-filter-toggle');
const connectionDot = document.getElementById('connection-dot');
const connectionLabel = document.getElementById('connection-label');
const modeBadge = document.getElementById('mode-badge');
const modeDot = document.getElementById('mode-dot');
const onlineDot = document.getElementById('online-dot');
const onlineLabel = document.getElementById('online-label');
const bleDot = document.getElementById('ble-dot');
const bleLabel = document.getElementById('ble-label');
const bleScanBtn = document.getElementById('ble-scan-btn');
const bleStatusText = document.getElementById('ble-status-text');
const bleDeviceList = document.getElementById('ble-device-list');

function addMessage(text, isUser = false) {
  conversation.classList.remove('hidden');
  const msg = document.createElement('div');
  msg.className = `msg ${isUser ? 'user' : 'robot'}`;
  msg.textContent = text;
  conversation.appendChild(msg);
  conversation.scrollTop = conversation.scrollHeight;
}

function setBleStatus(connected) {
  bleConnected = connected;
  bleDot.className = 'status-dot' + (connected ? ' connected' : '');
  bleLabel.textContent = connected ? 'Robot Paired' : 'No Robot';
  bleStatusText.textContent = connected ? 'Connected' : 'Not paired';
}

function setStatus(connected) {
  connectionDot.className = 'status-dot' + (connected ? ' connected' : '');
  connectionLabel.textContent = connected ? 'Connected' : 'Disconnected';
}

function setMode(mode) {
  const isPro = mode === 'pro';
  modeBadge.textContent = isPro ? 'Pro' : 'Safety';
  modeBadge.className = 'mode-badge ' + (isPro ? 'pro' : 'safety');
  modeDot.className = 'status-dot' + (isPro ? ' connected' : '');
}

function setOnline(on) {
  onlineDot.className = 'status-dot' + (on ? ' online' : '');
  onlineLabel.textContent = on ? 'Online' : 'Offline';
  onlineToggle.classList.toggle('active', on);
}

function setListeningState(listeningState) {
  switch (listeningState) {
    case 'dormant':
      eye.setState(EyeState.IDLE);
      break;
    case 'wake-word':
      eye.setState(EyeState.IDLE);
      break;
    case 'listening':
      eye.setState(EyeState.LISTENING);
      break;
    case 'thinking':
      eye.setState(EyeState.THINKING);
      break;
    case 'speaking':
      eye.setState(EyeState.SPEAKING);
      break;
  }
}

function addBleDeviceToList(device) {
  const existing = bleDeviceList.querySelector(`[data-id="${device.id}"]`);
  if (existing) return;

  const row = document.createElement('div');
  row.className = 'ble-device-row';
  row.dataset.id = device.id;
  row.innerHTML = `
    <div>
      <div class="ble-device-name">${device.name || 'Unknown Device'}</div>
      <div class="ble-device-meta">${device.rssi !== null ? device.rssi + ' dBm' : ''}</div>
    </div>
    <button class="secondary-btn ble-pair-btn">Pair</button>
  `;

  row.querySelector('.ble-pair-btn').addEventListener('click', async () => {
    bleStatusText.textContent = 'Connecting...';
    if (!window.__SIMULATED__) {
      try {
        await invoke('connect_ble', { deviceId: device.id });
        setBleStatus(true);
        bleDeviceList.classList.add('hidden');
      } catch (e) {
        bleStatusText.textContent = 'Failed: ' + e;
      }
    } else {
      setBleStatus(true);
      bleDeviceList.classList.add('hidden');
    }
  });

  bleDeviceList.appendChild(row);
}

document.getElementById('ble-scan-btn').addEventListener('click', async () => {
  bleDeviceList.innerHTML = '';
  bleDeviceList.classList.remove('hidden');
  bleStatusText.textContent = 'Scanning...';
  bleScanBtn.disabled = true;
  bleScanBtn.textContent = 'Scanning...';

  if (!window.__SIMULATED__) {
    try {
      const devices = await invoke('scan_ble_devices');
      bleDevices = devices;
      for (const d of devices) addBleDeviceToList(d);
      bleStatusText.textContent = devices.length + ' devices found';
    } catch (e) {
      bleStatusText.textContent = 'Scan failed';
      console.error(e);
    }
  } else {
    await new Promise(r => setTimeout(r, 1500));
    const fakeDevices = [
      { id: 'ble:1', name: 'WILL Robot Chassis', rssi: -65 },
      { id: 'ble:2', name: 'BLE Test Device', rssi: -78 },
    ];
    bleDevices = fakeDevices;
    for (const d of fakeDevices) addBleDeviceToList(d);
    bleStatusText.textContent = '2 devices found (simulated)';
  }

  bleScanBtn.disabled = false;
  bleScanBtn.textContent = 'Scan';
});

async function refreshState() {
  try {
    const state = await invoke('get_state');
    setStatus(state.connection === 'Connected');
    setMode(state.mode === 'Pro' ? 'pro' : 'safety');
    setOnline(state.online_mode);
    setListeningState(state.listening);
    proToggle.classList.toggle('active', state.mode === 'Pro');
    faceToggle.classList.toggle('active', state.face_enrolled);
    const isPro = state.mode === 'Pro';
    strictFilterToggle.classList.toggle('active', !isPro);
    if (window.__TAURI__) {
      const consent = await invoke('get_consent');
      conversationLogToggle.classList.toggle('active', consent.conversation_log_enabled);
    }
  } catch (e) {
    console.error('Failed to get state:', e);
  }
}

talkBtn.addEventListener('click', async () => {
  if (listening) {
    talkBtn.classList.remove('listening');
    listening = false;
    eye.setState(EyeState.IDLE);
    if (!window.__SIMULATED__) {
      await invoke('stop_listening');
    }
    return;
  }

  talkBtn.classList.add('listening');
  listening = true;
  eye.setState(EyeState.LISTENING);

  if (!window.__SIMULATED__) {
    await invoke('start_listening');
  }

  setTimeout(async () => {
    talkBtn.classList.remove('listening');
    listening = false;
    eye.setState(EyeState.THINKING);

    const userText = 'Hello!';
    addMessage(userText, true);

    let response;
    if (!window.__SIMULATED__) {
      response = await invoke('send_message', { text: userText });
    } else {
      await new Promise(r => setTimeout(r, 1000));
      response = 'Hey there! I\'m Will, your robot buddy! What should we do today?';
    }

    addMessage(response);
    eye.setState(EyeState.SPEAKING);

    setTimeout(() => {
      eye.setState(EyeState.IDLE);
      if (!window.__SIMULATED__) {
        invoke('stop_listening');
      }
    }, 2000);
  }, 2000);
});

settingsBtn.addEventListener('click', () => {
  settingsPanel.classList.remove('hidden');
});

settingsClose.addEventListener('click', () => {
  settingsPanel.classList.add('hidden');
});

proToggle.addEventListener('click', async () => {
  proMode = !proMode;
  proToggle.classList.toggle('active', proMode);
  if (!window.__SIMULATED__) {
    await invoke('set_mode', { mode: proMode ? 'pro' : 'safety' });
  }
  setMode(proMode ? 'pro' : 'safety');
});

onlineToggle.addEventListener('click', async () => {
  let on;
  if (!window.__SIMULATED__) {
    on = await invoke('toggle_online_mode');
  } else {
    onlineMode = !onlineMode;
    on = onlineMode;
  }
  setOnline(on);
});

faceToggle.addEventListener('click', async () => {
  const on = faceToggle.classList.contains('active');
  if (on) {
    if (!window.__SIMULATED__) {
      await invoke('delete_face_data');
    }
    faceToggle.classList.remove('active');
  } else {
    if (!window.__SIMULATED__) {
      try {
        await invoke('enroll_face');
        faceToggle.classList.add('active');
      } catch (e) {
        console.error('Face enrollment failed:', e);
      }
    } else {
      faceToggle.classList.add('active');
    }
  }
});

conversationLogToggle.addEventListener('click', async () => {
  const on = conversationLogToggle.classList.contains('active');
  const newState = !on;
  conversationLogToggle.classList.toggle('active', newState);
  if (!window.__SIMULATED__) {
    await invoke('set_conversation_logging', { enabled: newState });
  }
});

deleteDataBtn.addEventListener('click', async () => {
  if (!confirm('Delete all personal data? This cannot be undone.')) return;
  if (!window.__SIMULATED__) {
    await invoke('delete_all_data');
  }
  faceToggle.classList.remove('active');
  conversationLogToggle.classList.remove('active');
  refreshState();
});

strictFilterToggle.addEventListener('click', async () => {
  const on = strictFilterToggle.classList.contains('active');
  const newState = !on;
  strictFilterToggle.classList.toggle('active', newState);
  if (!window.__SIMULATED__) {
    const current = await invoke('get_guardrails_config');
    current.block_output_violence = newState;
    current.block_output_self_harm = newState;
    current.block_output_sexual = newState;
    current.block_output_harassment = newState;
    current.block_output_dangerous = newState;
    current.block_output_pii = newState;
    current.block_input_injection = newState;
    await invoke('set_guardrails_config', { config: current });
  }
});

if (window.__TAURI__) {
  refreshState();
  setInterval(refreshState, 3000);
} else {
  window.__SIMULATED__ = true;
  setStatus(false);
  setMode('safety');
  setOnline(false);
  setBleStatus(false);
  strictFilterToggle.classList.add('active');
  addMessage('Hi! I\'m Will. Tap the mic or say "Hey Robot" to talk!');
}
