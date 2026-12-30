// "Đo tự động": Rust runs the tests and reports here through a channel.
{
  const { invoke, Channel } = window.__TAURI__.core;
  const find = (id) => document.getElementById(id);
  const starts = [find('measure-full'), find('measure-quick')];
  const stop = find('measure-stop');
  const status = find('measure-status');
  const detail = find('measure-detail');
  const time = find('measure-time');
  const steps = find('measure-steps');
  const warning = find('measure-warning');
  let clock;
  let running = false;
  // When a start button was last pressed.
  let pressed = -Infinity;
  // Long enough for the second click of a double click.
  const DOUBLE_CLICK = 1000;

  function setRunning(on) {
    running = on;
    for (const button of [...starts, find('open')]) button.disabled = on;
    stop.disabled = !on;
    clearInterval(clock);
    if (!on) return;
    const since = Date.now();
    const tick = () => {
      const seconds = Math.floor((Date.now() - since) / 1000);
      time.textContent = `Đã ${Math.floor(seconds / 60)} phút ${seconds % 60} giây`;
    };
    tick();
    clock = setInterval(tick, 1000);
  }

  function show(update) {
    if (update.kind === 'step') {
      status.textContent = `Bước ${update.index}/${update.total}: ${update.name}`;
      detail.textContent = 'Đang chạy. Đừng đụng chuột, bàn phím.';
      // The progress must be in view. Only now: the window has its new size.
      if (update.index === 1) setTimeout(() => stop.scrollIntoView({ block: 'start' }), 300);
    } else if (update.kind === 'detail') {
      detail.textContent = update.text;
    } else if (update.kind === 'done') {
      const line = document.createElement('li');
      line.className = update.measured ? 'measured' : 'unmeasured';
      line.textContent = `${update.name}: ${update.message}`;
      steps.append(line);
    } else if (update.kind === 'warning') {
      warning.textContent = update.text;
    } else if (update.kind === 'finished') {
      setRunning(false);
      if (update.stopped) {
        status.textContent = 'Đã dừng đo.';
      } else if (update.allMeasured) {
        status.textContent = 'Đo xong cả bốn bước. Đạt hay không nằm trong báo cáo, xem mục 4.';
      } else {
        status.textContent = 'Đã chạy hết bốn bước, có bước không đo được, xem bên dưới.';
      }
      detail.textContent = '';
      showCaptureStatus();
    }
  }

  // The window moves as the measurement starts, so the second click of a double
  // click could land on a checklist answer or on "Dừng". It does nothing.
  document.addEventListener(
    'click',
    (event) => {
      if (event.detail === 0 || performance.now() - pressed > DOUBLE_CLICK) return;
      event.preventDefault();
      event.stopPropagation();
    },
    true,
  );

  async function start(mode) {
    if (running) return;
    pressed = performance.now();
    const onUpdate = new Channel();
    onUpdate.onmessage = show;
    steps.replaceChildren();
    status.textContent = 'Đang chuẩn bị';
    detail.textContent = '';
    warning.textContent = '';
    setRunning(true);
    try {
      await invoke('start_measure', { mode, onUpdate });
    } catch (error) {
      setRunning(false);
      status.textContent = `Không đo được: ${error}`;
    }
  }

  find('measure-full').addEventListener('click', () => start('full'));
  find('measure-quick').addEventListener('click', () => start('quick'));
  stop.addEventListener('click', () => {
    stop.disabled = true;
    detail.textContent = 'Đang dừng';
    invoke('stop_measure').catch((error) => {
      status.textContent = `Lỗi: ${error}`;
    });
  });
}
