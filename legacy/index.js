const { spawn } = require('child_process');
const path = require('path');

const script = path.join(__dirname, '_tray_temp.ps1');
const child = spawn('powershell.exe', [
  '-STA', '-ExecutionPolicy', 'Bypass', '-NoProfile', '-WindowStyle', 'Hidden', '-File', script
], { detached: true, stdio: 'ignore', windowsHide: true });
child.unref();
