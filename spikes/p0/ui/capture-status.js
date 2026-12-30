// Tells on the control window which shortcut opens quick capture, or why none does.
const captureStatus = document.createElement('p');
document.querySelector('#system-status').append(captureStatus);
function showCaptureStatus() {
  window.__TAURI__.core.invoke('capture_status').then(
    (shortcut) => {
      captureStatus.removeAttribute('role');
      captureStatus.textContent = `Ghi nhanh từ mọi ứng dụng: ${shortcut}.`;
    },
    (shortcut) => {
      captureStatus.setAttribute('role', 'alert');
      captureStatus.textContent = `Không dùng được phím tắt ${shortcut}. Có thể ứng dụng khác đang giữ tổ hợp này.`;
    },
  );
}
showCaptureStatus();
