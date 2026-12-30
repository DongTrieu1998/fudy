// "Thử tay" and "Kết quả". The items come from Rust, which also does the saving.
// What is typed to try the keyboard stays in the page; only whether it matched
// is sent. No key is intercepted, so input methods work as anywhere else.
{
  const { invoke, Channel } = window.__TAURI__.core;
  const find = (id) => document.getElementById(id);
  const status = find('checklist-status');
  // Stays in view however far the page is scrolled.
  const saveError = find('save-error');
  const boxes = [
    { element: find('try-textarea'), key: 'textarea', read: (e) => e.value },
    { element: find('try-editable'), key: 'editable', read: (e) => e.innerText },
  ];
  const CHOICES = [
    ['pass', 'Đúng'],
    ['fail', 'Sai'],
    ['untried', 'Chưa thử'],
  ];
  let answers = { items: {}, typing: {} };
  let sample = '';
  // The saved answers could not be read: nothing may replace them yet.
  let blocked = false;
  // Saving before they arrive would replace them with an empty list.
  let loaded = false;
  let retrying = false;

  function fail(error) {
    status.textContent = '';
    saveError.textContent = `Lỗi checklist: ${error}`;
  }

  // Adds the answers saved earlier under those given since this page opened.
  function merge(old) {
    for (const [code, was] of Object.entries(old.items)) {
      const now = answers.items[code] ?? { choice: 'untried', note: '' };
      const choice = now.choice === 'untried' ? was.choice : now.choice;
      const note = now.note || was.note;
      answers.items[code] = { choice, note };
      const radio = document.querySelector(`input[name="${code}"][value="${choice}"]`);
      if (radio) radio.checked = true;
      const field = document.querySelector(`input[data-code="${code}"]`);
      if (field) field.value = note;
    }
    for (const { key } of boxes) answers.typing[key] ??= old.typing[key];
  }

  function save() {
    // What changes while the old answers are being read goes with the next save.
    if (!loaded || retrying) return;
    retrying = blocked;
    invoke('save_checklist', { answers }).then(
      (recovered) => {
        retrying = false;
        if (!recovered) return;
        blocked = false;
        saveError.textContent = '';
        status.textContent = recovered.notice ?? 'Đã đọc lại được checklist.';
        merge(recovered.answers);
        save();
      },
      (error) => {
        retrying = false;
        fail(error);
      },
    );
  }

  function element(tag, text, attributes = {}) {
    const node = document.createElement(tag);
    node.textContent = text;
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
    return node;
  }

  function drawItem({ code, title, help }, noteLimit) {
    const current = () => answers.items[code] ?? { choice: 'untried', note: '' };
    const answer = current();
    const box = element('fieldset', '', { class: 'item' });
    box.append(element('legend', `${code} · ${title}`), element('p', help));
    const update = (change) => {
      answers.items[code] = { ...current(), ...change };
      save();
    };
    for (const [value, text] of CHOICES) {
      const label = element('label', '');
      const radio = element('input', '', { type: 'radio', name: code, value });
      radio.checked = answer.choice === value;
      radio.addEventListener('change', () => update({ choice: value }));
      label.append(radio, text);
      box.append(label);
    }
    const note = element('input', '', {
      type: 'text',
      class: 'note-input',
      maxlength: noteLimit,
      'data-code': code,
      placeholder: 'Ghi chú',
      'aria-label': `Ghi chú ${code}`,
    });
    note.value = answer.note;
    note.addEventListener('input', () => update({ note: note.value }));
    box.append(note);
    return box;
  }

  // Spaces typed in an editable box may be no-break spaces.
  const normalize = (text) => text.replaceAll('\u00a0', ' ').normalize('NFC').trimEnd();

  function judge(typed) {
    const expected = [...sample];
    const actual = [...typed];
    let at = 0;
    while (at < actual.length && actual[at] === expected[at]) at += 1;
    if (at === expected.length && at === actual.length) return 'Khớp câu mẫu.';
    if (at === actual.length) return `Đúng đến đây, còn thiếu từ ký tự ${at + 1}.`;
    return `Khác từ ký tự ${at + 1}: “…${actual.slice(Math.max(0, at - 8), at + 4).join('')}…”.`;
  }

  // What is saved is always what the box holds now, so that closing the app at
  // any moment keeps the last try. An empty box has no result.
  function compare({ element: box, key, read }) {
    const typed = normalize(read(box));
    find(`${box.id}-result`).textContent = typed === '' ? '' : judge(typed);
    const matched = typed === '' ? null : typed === sample;
    if ((answers.typing[key] ?? null) !== matched) {
      answers.typing[key] = matched;
      save();
    }
  }

  for (const box of boxes) {
    let composing = false;
    box.element.addEventListener('compositionstart', () => {
      composing = true;
    });
    box.element.addEventListener('compositionend', () => {
      composing = false;
      compare(box);
    });
    box.element.addEventListener('input', (event) => {
      if (!composing && !event.isComposing) compare(box);
    });
  }
  find('try-clear').addEventListener('click', () => {
    for (const box of boxes) {
      box.element.value = '';
      if (box.element.isContentEditable) box.element.textContent = '';
      compare(box);
    }
    boxes[0].element.focus();
  });

  async function load() {
    const onSaved = new Channel();
    onSaved.onmessage = (failure) => {
      if (failure) {
        fail(`${failure} App sẽ thử lại.`);
      } else {
        saveError.textContent = '';
        status.textContent = 'Đã lưu.';
      }
    };
    const page = await invoke('load_checklist', { onSaved });
    answers = page.answers;
    loaded = true;
    sample = page.sample.normalize('NFC');
    find('sample').textContent = sample;
    for (const group of page.groups) {
      find('checklist').append(element('h3', group.title));
      for (const item of group.items) find('checklist').append(drawItem(item, page.noteLimit));
    }
    for (const { element: box, key } of boxes) {
      const last = answers.typing[key];
      if (typeof last === 'boolean') {
        find(`${box.id}-result`).textContent = `Lần gõ cuối: ${last ? 'khớp' : 'không khớp'}.`;
      }
    }
    blocked = page.blocked;
    if (blocked) fail(page.notice);
    else if (page.notice) status.textContent = page.notice;
  }
  load().catch(fail);

  const folderStatus = find('folder-status');
  invoke('results_folder').then(
    (folder) => {
      find('folder').textContent = folder;
    },
    (error) => {
      folderStatus.textContent = `Lỗi: ${error}`;
    },
  );
  find('open-folder').addEventListener('click', () => {
    folderStatus.textContent = '';
    invoke('open_results').catch((error) => {
      folderStatus.textContent = `Lỗi: ${error}`;
    });
  });
}
