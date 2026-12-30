// Shows on the control window which app is on top. Fudy itself is left out.
const foregroundStatus = document.createElement('p');
// A file name may be long and without a space.
foregroundStatus.style.overflowWrap = 'anywhere';
document.querySelector('#system-status').append(foregroundStatus);
const onFront = new window.__TAURI__.core.Channel();
const showFront = (text) => {
  foregroundStatus.textContent = `App đang ở trên cùng: ${text}`;
};
// Marks that turn the direction of text could make a name read as another one.
const plain = (name) => name.replace(/[\u202a-\u202e\u2066-\u2069]/g, '\ufffd');
onFront.onmessage = ({ kind, name }) => {
  showFront(kind === 'app' ? plain(name) : kind === 'unknown' ? 'không đọc được tên' : 'không có');
};
showFront('chưa biết');
window.__TAURI__.core
  .invoke('watch_foreground', { onChange: onFront })
  .catch(() => showFront('chưa hỗ trợ trên máy này'));
