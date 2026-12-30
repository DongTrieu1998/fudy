const { invoke, Channel } = window.__TAURI__.core;
const form = document.querySelector('form');
const status = document.querySelector('[role=status]');

// Notes also close by Esc on a note or by Alt+F4, which this page does not see.
const onClosed = new Channel();
onClosed.onmessage = (failure) => {
  status.textContent = failure ? `Lỗi: ${failure}` : 'Đã đóng note.';
};
invoke('watch_notes', { onClosed }).catch(reportFailure);

async function run(command, args, done) {
  try {
    // `open_notes` answers false when the notes were closed while opening.
    if ((await invoke(command, args)) !== false) status.textContent = done;
  } catch (error) {
    status.textContent = `Lỗi: ${error}`;
  }
}

const close = () => run('close_notes', {}, 'Đã đóng note.');

form.addEventListener('submit', (event) => {
  event.preventDefault();
  const data = new FormData(form);
  run(
    'open_notes',
    { approach: data.get('approach'), count: Number(data.get('count')) },
    'Đã mở note. Nhấn Esc để đóng.',
  );
});
document.querySelector('#close').addEventListener('click', close);
window.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') close();
});
window.addEventListener('load', reportReady);
