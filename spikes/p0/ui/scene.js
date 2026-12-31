const { invoke } = window.__TAURI__.core;
const { getCurrentWindow } = window.__TAURI__.window;

const SAMPLES = [
  {
    title: 'Đi chợ',
    items: [
      ['Rau muống', true],
      ['Trứng gà', false],
      ['Nước mắm', false],
    ],
  },
  { title: 'Họp thứ Hai', text: 'Chốt lịch phát hành.\nGửi biên bản trước 5 giờ chiều.' },
  { title: 'Ý tưởng', text: 'Ghi nhanh bằng phím tắt, không cần mở cửa sổ quản lý.' },
  {
    title: 'Cuối tuần',
    items: [
      ['Tưới cây', false],
      ['Gọi cho mẹ', false],
      ['Đổ xăng', true],
    ],
  },
  { title: 'Sách đang đọc', text: 'Tôi thấy hoa vàng trên cỏ xanh, trang 142.' },
  { title: 'Điện nước', text: 'Đóng trước ngày 10.\nNhớ giữ lại biên lai.' },
];

function element(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

// The drawing of design/prototype/index.html at full lift: straight top edge,
// bottom-right corner curled, shadow deepest under the curl.
function drawPaper(id, w, h) {
  const f = (x) => x.toFixed(1);
  const l = Math.min(1, h / 130);
  const up = 9 * l;
  const s = ((id * 37) % 19) / 19;
  const t = ((id * 53) % 23) / 23;
  const out = `M.4 .3L${w} 0L${w} ${f(h * 0.4)}C${w} ${f(h * 0.72)} ${f(w - 0.6 * l)} ${f(h - up * 2.4)} ${f(w - 3.4 * l)} ${f(h - up)}C${f(w * 0.87)} ${f(h - up * 0.32)} ${f(w * 0.74)} ${h} ${f(w * 0.5)} ${h}L.6 ${f(h - 0.5)}Z`;
  const r = Math.min(110, h * 0.62, w * 0.5);
  const cx = w * (0.1 + 0.25 * s);
  const cy = h * (0.55 + 0.2 * t);
  const crease = `q${f(w * 0.2)} ${f(-h * 0.05 - 6)} ${f(w * (0.42 + 0.2 * t))} ${f(h * (0.12 - 0.3 * s))}`;
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', 'paper');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = `<defs>
<linearGradient id="pps${id}" x1="0" x2="1" y1=".2" y2="1"><stop offset=".1" class="sh-near"/><stop offset=".6" class="sh-mid"/><stop offset="1" class="sh-far"/></linearGradient>
<linearGradient id="ppc${id}" gradientUnits="userSpaceOnUse" x1="${f(w - r)}" y1="${f(h - r)}" x2="${w}" y2="${h}"><stop class="shade" stop-opacity="0"/><stop offset=".42" class="shade" stop-opacity="${f(0.075 * l * 10) / 10}"/><stop offset=".68" class="lit" stop-opacity="0"/><stop offset="1" class="lit-curl"/></linearGradient>
<linearGradient id="ppt${id}" x2="0" y2="1"><stop class="lit" stop-opacity=".16"/><stop offset=".5" class="lit" stop-opacity="0"/><stop offset="1" class="shade" stop-opacity=".045"/></linearGradient>
<linearGradient id="ppk${id}"><stop stop-color="#fff" stop-opacity="0"/><stop offset=".5" stop-color="#fff" stop-opacity="1"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="ppj${id}"><stop stop-color="#5a3d10" stop-opacity="0"/><stop offset=".5" stop-color="#5a3d10" stop-opacity="1"/><stop offset="1" stop-color="#5a3d10" stop-opacity="0"/></linearGradient>
<clipPath id="clip-${id}"><path d="${out}"/></clipPath></defs>
<path filter="url(#b2)" fill="url(#pps${id})" d="M7 ${f(h * 0.35)}L${f(w - 6)} ${f(h * 0.3)}L${f(w + 1.5 * l)} ${f(h + 5 * l)}C${f(w * 0.82)} ${f(h + 9 * l)} ${f(w * 0.5)} ${f(h + 3 * l)} 6 ${f(h - 1)}Z"/>
<path filter="url(#b1)" class="contact" fill-opacity=".26" d="M1.5 6L${f(w - 1)} 6L${f(w - 0.5)} ${f(h * 0.75)}L${f(w - 1.5 * l)} ${f(h - up * 0.25)}C${f(w * 0.8)} ${f(h + 2.4)} ${f(w * 0.5)} ${f(h + 1.8)} 1.5 ${f(h + 1)}Z"/>
<path class="sheet" d="${out}"/>
<g clip-path="url(#clip-${id})"><rect width="${w}" height="${h}" fill="url(#ppt${id})"/>
<g filter="url(#b3)" fill="none" stroke-width="1.3"><path stroke="url(#ppj${id})" stroke-opacity=".17" d="M${f(cx)} ${f(cy + 1.2)}${crease}"/><path stroke="url(#ppk${id})" stroke-opacity=".4" d="M${f(cx)} ${f(cy)}${crease}"/></g>
<rect width="${w}" height="${h}" fill="url(#ppc${id})"/><rect class="grain" width="${w}" height="${h}" fill="url(#grain)"/></g>
<path class="edge" d="${out}"/>`;
  return svg;
}

// The layer of this window, `pinned` or `normal`, in the `layers` approach.
const layer = /-(pinned|normal)$/.exec(getCurrentWindow().label)?.[1];

function noteElement(index) {
  const sample = SAMPLES[index % SAMPLES.length];
  const body = sample.items
    ? element(
        'ul',
        {},
        ...sample.items.map(([text, done]) =>
          element('li', { textContent: text, className: done ? 'done' : '' }),
        ),
      )
    : element('div', { textContent: sample.text });
  const footer = element('footer', {}, `Note ${index + 1}`);
  const note = element(
    'article',
    { className: `note color-${index % 5}` },
    drawPaper(index + 1, 240, 200),
    element('h2', { textContent: sample.title }),
    element('div', { className: 'mid' }, body),
    footer,
  );
  note.dataset.note = index;
  if (layer) footer.append(pinButton(note, index));
  return note;
}

function pinButton(note, index) {
  const button = element('button', { type: 'button', className: 'pin', textContent: 'Ghim' });
  const show = (pinned) => button.setAttribute('aria-pressed', String(pinned));
  show(layer === 'pinned');
  button.addEventListener('click', async () => {
    // No second press and no drag until the note has left.
    button.disabled = true;
    note.dataset.moving = 'true';
    // Now, as the other layer will show it: waiting for the move would leave the
    // button out of step with the presses.
    show(layer !== 'pinned');
    const x = parseFloat(note.style.left);
    const y = parseFloat(note.style.top);
    try {
      await invoke('switch_layer', { note: index, x, y });
    } catch (error) {
      console.error(error);
      show(layer === 'pinned');
      button.disabled = false;
      delete note.dataset.moving;
    }
  });
  return button;
}

// The outline of each paper, read back from the drawing itself, so that the app
// lets clicks through exactly where nothing is drawn but shadow. Kept per note,
// relative to its drawing: a click right after a drop must not wait for it.
let outlines = new WeakMap();

function measure(edge) {
  const length = edge.getTotalLength();
  const steps = Math.ceil(length / 2);
  const points = Array.from({ length: steps }, (_, i) => {
    const point = edge.getPointAtLength((length * i) / steps);
    return [point.x, point.y];
  });
  // Points along a straight line say nothing: without them there is far less to
  // send. A point goes only if every one skipped so far stays near the new edge.
  const kept = [points[0]];
  let from = 0;
  for (let i = 1; i < steps; i++) {
    const [ax, ay] = points[from];
    const [cx, cy] = points[(i + 1) % steps];
    const limit = 0.25 * Math.hypot(cx - ax, cy - ay);
    const strays = ([x, y]) => Math.abs((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) > limit;
    if (points.slice(from + 1, i + 1).some(strays)) {
      kept.push(points[i]);
      from = i;
    }
  }
  return kept;
}

function outline(note) {
  const svg = note.querySelector('.paper');
  if (!outlines.has(note)) outlines.set(note, measure(svg.querySelector('.edge')));
  const { left, top } = svg.getBoundingClientRect();
  return outlines.get(note).map(([x, y]) => [left + x, top + y]);
}

// While a note of the overlay is carried, the whole window takes the mouse. The
// drop can reach the page late, and a click right after it must not fall through
// to the window underneath.
function wholeWindow() {
  const { innerWidth: w, innerHeight: h } = window;
  return [
    [0, 0],
    [w, 0],
    [w, h],
    [0, h],
  ];
}

async function sendShapes() {
  const shapes = document.querySelector('.note.drag')
    ? [wholeWindow()]
    : Array.from(document.querySelectorAll('.note'), outline);
  return invoke('set_note_shapes', { shapes, ratio: window.devicePixelRatio });
}

let sending = null;
let stale = false;

// Never two at once, so they arrive in order; what changed meanwhile goes next.
// Done once all of it has arrived.
function updateShapes() {
  stale = true;
  sending ??= (async () => {
    while (stale) {
      stale = false;
      await sendShapes().catch(console.error);
    }
    sending = null;
  })();
  return sending;
}

// After a change of size or scale.
function remeasure() {
  outlines = new WeakMap();
  updateShapes();
}

// Another monitor may have another scale without the CSS size changing, so
// `resize` alone misses it. The query only matches one scale: renew it each time.
function watchScale() {
  window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`).addEventListener(
    'change',
    () => {
      remeasure();
      watchScale();
    },
    { once: true },
  );
}

let front = 0; // Not `top`: that name is taken by the window itself.

function moveTo(note, x, y) {
  // The paper and its shadow stay on the overlay, so a note can never be dropped
  // out of reach. The margins are the ones of src-tauri/src/layout.rs.
  const clamp = (value, min, max) => Math.max(min, Math.min(value, max));
  note.style.left = `${clamp(x, 10, window.innerWidth - note.offsetWidth - 22)}px`;
  note.style.top = `${clamp(y, 4, window.innerHeight - note.offsetHeight - 28)}px`;
}

// Approach B: the notes move inside the overlay.
function dragInPage(note) {
  let grab = null;
  let moved = false;
  note.addEventListener('pointerdown', (event) => {
    // The button is for pressing, and a note on its way out stays put.
    if (event.button !== 0 || note.dataset.moving || event.target.closest('button')) return;
    grab = [event.clientX - note.offsetLeft, event.clientY - note.offsetTop];
    note.setPointerCapture(event.pointerId);
    note.style.zIndex = ++front;
    note.classList.add('drag');
    moved = false;
  });
  const drop = () => {
    grab = null;
    note.classList.remove('drag');
    updateShapes();
  };
  // On the window: should the release get lost (the screen was locked), the next
  // move anywhere ends the drag, or the overlay would go on blocking the screen.
  window.addEventListener('pointermove', (event) => {
    if (!grab) return;
    if (!(event.buttons & 1)) {
      drop();
      return;
    }
    moveTo(note, event.clientX - grab[0], event.clientY - grab[1]);
    if (!moved) updateShapes();
    moved = true;
  });
  note.addEventListener('lostpointercapture', drop);
}

// Approach A: the note is its own window, which the app moves after the pointer.
// The system's own move is no use here: asked for just as the button goes up, it
// misses the release and keeps hold of the pointer and keyboard, Esc included.
function dragWindow(note) {
  let grab = [0, 0]; // Where the paper was last pressed, in CSS pixels of the window.
  let held = false;
  let dragging = false;
  let wanted = false; // The window is behind the pointer.
  let busy = false; // A frame or a move is under way: never queue a second one.

  // Only says where the paper is held: the command reads the pointer itself, so
  // a move sent late still goes to the latest position.
  async function send() {
    wanted = false;
    const [x, y] = grab;
    try {
      await invoke('move_note', { x, y, ratio: window.devicePixelRatio });
    } catch (error) {
      console.error(error);
    }
  }
  async function follow() {
    wanted = true;
    if (busy) return;
    busy = true;
    while (wanted) {
      await new Promise(requestAnimationFrame);
      if (wanted) await send();
    }
    busy = false;
  }
  // Measured from the press, so the window loses none of the way. It has not
  // moved yet when this matters, so its coordinates still compare.
  const travelled = (event) => Math.hypot(event.clientX - grab[0], event.clientY - grab[1]) > 3;
  const cancel = () => {
    held = false;
    wanted = false;
  };

  const release = (event) => {
    held = false;
    // At once, not at the next frame: the pointer may not stay where it was let go.
    if (dragging || travelled(event)) send().then(updateShapes);
  };

  note.addEventListener('pointerdown', (event) => {
    if (event.button !== 0) return;
    grab = [event.clientX, event.clientY];
    held = true;
    dragging = false;
    // Keeps the events coming when the pointer outruns the window.
    note.setPointerCapture(event.pointerId);
  });
  note.addEventListener('pointermove', (event) => {
    if (!held) return;
    // With another button still down, letting go of the left one is only a move.
    if (!(event.buttons & 1)) return release(event);
    dragging ||= travelled(event);
    if (dragging) follow();
  });
  note.addEventListener('pointerup', (event) => {
    if (held && event.button === 0) release(event);
  });
  note.addEventListener('pointercancel', cancel);
  // Another monitor may have another scale, and the grab point moves with it.
  window.addEventListener('resize', () => {
    if (held && dragging) follow();
  });
}

// WebKit does not repaint a pattern whose image arrives after the paper was drawn,
// so the grain has to be there before the first note is.
function loadGrain() {
  const image = document.querySelector('#grain image');
  return new Promise((resolve, reject) => {
    // In case neither event ever comes: well before the smoke timeout.
    setTimeout(() => reject(new Error('grain.png did not load in time')), 20000);
    image.addEventListener('load', resolve, { once: true });
    image.addEventListener('error', () => reject(new Error('grain.png did not load')), {
      once: true,
    });
    image.setAttribute('href', 'grain.png');
  });
}

const findNote = (index) => document.querySelector(`.note[data-note="${index}"]`);

// Draws a note, in front of the others, unless the page has it already.
function addNote(index, x, y) {
  const found = findNote(index);
  if (found) return found;
  const note = noteElement(index);
  note.style.left = `${x}px`;
  note.style.top = `${y}px`;
  note.style.zIndex = ++front;
  const inOverlay = getCurrentWindow().label.startsWith('overlay-');
  (inOverlay ? dragInPage : dragWindow)(note);
  document.body.append(note);
  return note;
}

// Two animation frames, or a moment if the webview holds frames back. Says which.
function painted() {
  return new Promise((resolve) => {
    setTimeout(() => resolve('timer'), 200);
    requestAnimationFrame(() => requestAnimationFrame(() => resolve('frames')));
  });
}

// A note arrives from the other layer of this monitor, or has arrived there.
async function onLayerMessage({ kind, note: index, x, y }) {
  if (kind === 'remove') {
    findNote(index)?.remove();
    await updateShapes();
    return;
  }
  const note = addNote(index, x, y);
  const button = note.querySelector('.pin');
  // Not to be moved on until the other layer has been told to drop its copy.
  button.disabled = true;
  note.dataset.moving = 'true';
  await updateShapes();
  const by = await painted();
  try {
    await invoke('note_drawn', { note: index, painted: by });
  } finally {
    button.disabled = false;
    delete note.dataset.moving;
  }
}

// A measurement must know if a layer stops painting because it is covered. Until
// the first paint, WebView2 may call a window that is not shown yet hidden for a
// moment, so only a page that stays hidden is reported then; afterwards, at once.
// Returns what to call once the page has painted.
function watchHidden() {
  let hasPainted = false;
  let stillHidden;
  const isHidden = () => document.visibilityState === 'hidden';
  const report = () => {
    if (isHidden()) invoke('layer_hidden').catch(console.error);
  };
  const onChange = () => {
    if (hasPainted) return report();
    clearTimeout(stillHidden);
    if (isHidden()) stillHidden = setTimeout(report, 5000);
  };
  document.addEventListener('visibilitychange', onChange);
  onChange();
  return () => {
    hasPainted = true;
    clearTimeout(stillHidden);
    report();
  };
}

async function main() {
  const onPainted = layer ? watchHidden() : null;
  await loadGrain();
  if (layer) {
    const onMessage = new window.__TAURI__.core.Channel();
    onMessage.onmessage = (message) => onLayerMessage(message).catch(console.error);
    await invoke('watch_layer', { onMessage });
    // Captured, so that a button or a drag cannot keep it from getting here.
    const raise = () => invoke('raise_layer').catch(console.error);
    window.addEventListener('pointerdown', raise, true);
  }
  for (const [index, x, y] of await invoke('scene_notes')) addNote(index, x, y);
  await updateShapes();
  window.addEventListener('resize', remeasure);
  watchScale();
  reportReady();
  // The same two frames as `reportReady`: a covered page does not get them.
  if (onPainted) requestAnimationFrame(() => requestAnimationFrame(onPainted));
}

window.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') invoke('close_notes').catch(console.error);
});
main().catch(reportFailure);
