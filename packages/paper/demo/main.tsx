import '../src/tokens.css';
import './demo.css';

import { StrictMode, useCallback, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent, ReactNode } from 'react';
import { createRoot } from 'react-dom/client';

import { Paper } from '../src/index';
import type { PaperColor, PaperState } from '../src/index';

interface DragSession {
  pointerId: number;
  startX: number;
  startY: number;
  originX: number;
  originY: number;
}

interface DemoNoteProps {
  noteId: string;
  color: PaperColor;
  width?: number;
  height?: number;
  restLift?: number;
  collapsed?: boolean;
  forcedState: PaperState | null;
  children: ReactNode;
}

function readForcedState(): PaperState | null {
  const value = new URLSearchParams(window.location.search).get('state');
  if (value === 'hover' || value === 'drag') {
    return value;
  }
  return null;
}

function DemoNote({
  noteId,
  color,
  width,
  height,
  restLift = 1,
  collapsed = false,
  forcedState,
  children,
}: DemoNoteProps) {
  const [hovered, setHovered] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const dragRef = useRef<DragSession | null>(null);

  const handlePointerEnter = (event: ReactPointerEvent<HTMLElement>): void => {
    if (event.pointerType === 'mouse') {
      setHovered(true);
    }
  };

  const handlePointerLeave = (event: ReactPointerEvent<HTMLElement>): void => {
    if (event.pointerType === 'mouse') {
      setHovered(false);
    }
  };

  const handlePointerDown = (event: ReactPointerEvent<HTMLElement>): void => {
    if (event.button !== 0) {
      return;
    }
    const target = event.target;
    if (target instanceof HTMLElement && target.closest('textarea, .demo-resizable-inner')) {
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      originX: offset.x,
      originY: offset.y,
    };
    setDragging(true);
  };

  const handlePointerMove = (event: ReactPointerEvent<HTMLElement>): void => {
    const session = dragRef.current;
    if (!session || session.pointerId !== event.pointerId) {
      return;
    }
    setOffset({
      x: session.originX + (event.clientX - session.startX),
      y: session.originY + (event.clientY - session.startY),
    });
  };

  const endDrag = (event: ReactPointerEvent<HTMLElement>): void => {
    const session = dragRef.current;
    if (!session || session.pointerId !== event.pointerId) {
      return;
    }
    dragRef.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    setDragging(false);
  };

  const state: PaperState = forcedState ?? (dragging ? 'drag' : hovered ? 'hover' : 'rest');

  return (
    <article
      className={collapsed ? 'demo-note demo-note-collapsed' : 'demo-note'}
      data-dragging={dragging ? 'true' : undefined}
      style={{
        width: width !== undefined ? `${String(width)}px` : undefined,
        height: height !== undefined ? `${String(height)}px` : undefined,
        transform: `translate(${String(offset.x)}px, ${String(offset.y)}px)`,
      }}
      onPointerEnter={handlePointerEnter}
      onPointerLeave={handlePointerLeave}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
    >
      <Paper noteId={noteId} color={color} state={state} restLift={restLift} />
      {children}
    </article>
  );
}

function AutoGrowNote({ forcedState }: { forcedState: PaperState | null }) {
  const [text, setText] = useState(
    'Gõ thêm vài dòng để thấy tờ giấy tự kéo dài theo nội dung.\nGóc cong và nếp nhăn sẽ tự điều chỉnh ngay.',
  );

  const fitHeight = useCallback((el: HTMLTextAreaElement | null): void => {
    if (!el) {
      return;
    }
    el.style.height = 'auto';
    el.style.height = `${String(el.scrollHeight)}px`;
  }, []);

  return (
    <DemoNote
      noteId="019425a8-7c10-7000-8000-000000000020"
      color="cream"
      width={256}
      forcedState={forcedState}
    >
      <div className="demo-note-inner">
        <h3 className="demo-title">Tự giãn theo nội dung</h3>
        <textarea
          ref={fitHeight}
          className="demo-textarea"
          rows={3}
          aria-label="Nội dung tự giãn"
          value={text}
          onChange={(event) => {
            setText(event.target.value);
            fitHeight(event.target);
          }}
        />
        <p className="demo-muted">#tự-giãn · Nhập thêm dòng mới</p>
      </div>
    </DemoNote>
  );
}

const COLOR_SAMPLES: readonly {
  id: string;
  color: PaperColor;
  title: string;
  body: string;
  muted: string;
}[] = [
  {
    id: '019425a8-7c10-7000-8000-000000000001',
    color: 'cream',
    title: 'Vàng kem — Họp nhóm',
    body: 'Chốt kế hoạch quý 1 và rà soát lại tiến độ các hạng mục chính trong tuần.',
    muted: '09:00 ngày mai · #việc',
  },
  {
    id: '019425a8-7c10-7000-8000-000000000002',
    color: 'peach',
    title: 'Hồng đào — Gọi Minh Phát',
    body: 'Hỏi khoản 48,2 triệu đã quá hạn. Nhờ họ gửi lại biên bản đối chiếu sớm.',
    muted: 'Bảng tính · #công-nợ',
  },
  {
    id: '019425a8-7c10-7000-8000-000000000003',
    color: 'sage',
    title: 'Xanh sage — Đặt phòng',
    body: 'Đi Mù Cang Chải giữa tuần cho đỡ đông. Khởi hành sau 8 giờ sáng.',
    muted: 'Trình duyệt · #cá-nhân',
  },
  {
    id: '019425a8-7c10-7000-8000-000000000004',
    color: 'powder',
    title: 'Xanh phấn — Tờ khai',
    body: 'Kiểm tra lại biên nhận tháng 11 trước khi gửi cho kế toán.',
    muted: '15:30 hôm nay · #việc',
  },
  {
    id: '019425a8-7c10-7000-8000-000000000005',
    color: 'ivory',
    title: 'Trắng ngà — Mua đồ',
    body: 'Sữa tươi không đường, trứng gà ta, cà phê rang xay và bánh mì.',
    muted: '#cá-nhân · Hôm nay',
  },
];

function DemoApp() {
  const forcedState = readForcedState();

  return (
    <main className="demo-page">
      <header className="demo-header">
        <h1>Fudy — Thử nghiệm chất giấy</h1>
        <p>
          Rê chuột để nhấc góc giấy, nhấn giữ và kéo để di chuyển. Thêm <code>?state=hover</code>{' '}
          hoặc <code>?state=drag</code> trên URL để cố định trạng thái.
        </p>
      </header>

      <section className="demo-section">
        <h2>Năm màu giấy (236 × 200)</h2>
        <div className="demo-row">
          {COLOR_SAMPLES.map((sample) => (
            <DemoNote
              key={sample.color}
              noteId={sample.id}
              color={sample.color}
              width={236}
              height={200}
              forcedState={forcedState}
            >
              <div className="demo-note-inner">
                <h3 className="demo-title">{sample.title}</h3>
                <p className="demo-body">{sample.body}</p>
                <p className="demo-muted">{sample.muted}</p>
              </div>
            </DemoNote>
          ))}
        </div>
      </section>

      <section className="demo-section">
        <h2>Kích thước khác nhau</h2>
        <div className="demo-row">
          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000010"
            color="cream"
            width={180}
            height={96}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">180 × 96</h3>
              <p className="demo-muted">Kích thước nhỏ nhất</p>
            </div>
          </DemoNote>

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000011"
            color="ivory"
            width={236}
            height={42}
            collapsed
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">236 × 42 (thu gọn)</h3>
            </div>
          </DemoNote>

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000012"
            color="sage"
            width={236}
            height={130}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">236 × 130</h3>
              <p className="demo-body">Ngưỡng chiều cao để góc giấy cong đủ 9 px.</p>
              <p className="demo-muted">130 px</p>
            </div>
          </DemoNote>

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000013"
            color="peach"
            width={236.5}
            height={151.25}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">236,5 × 151,25</h3>
              <p className="demo-body">Kích thước lẻ giữ nguyên phần thập phân từ contentRect.</p>
              <p className="demo-muted">Subpixel</p>
            </div>
          </DemoNote>

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000014"
            color="powder"
            width={520}
            height={420}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">520 × 420 — Ghi chú cỡ lớn</h3>
              <p className="demo-body">
                Khi note lớn hơn, vân giấy lặp liền mạch theo ô 420 × 420 px, bóng đổ mềm sâu dần về
                góc dưới bên phải và không bị cắt mép.
              </p>
              <p className="demo-muted">520 × 420 px · #bố-cục</p>
            </div>
          </DemoNote>
        </div>
      </section>

      <section className="demo-section">
        <h2>Tự giãn, đổi kích thước và thẻ</h2>
        <div className="demo-row">
          <AutoGrowNote forcedState={forcedState} />

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000021"
            color="sage"
            forcedState={forcedState}
          >
            <div className="demo-resizable-inner">
              <h3 className="demo-title">Đổi kích thước tự do</h3>
              <p className="demo-body">
                Kéo góc dưới bên phải của khung bên trong để đổi cỡ. Bóng đổ nằm ngoài không bị cắt.
              </p>
              <p className="demo-muted">resize: both trên phần tử con</p>
            </div>
          </DemoNote>

          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000022"
            color="peach"
            width={236}
            height={160}
            restLift={0.6}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">Thẻ trong quản lý</h3>
              <p className="demo-body">
                Độ nhấc nghỉ 0,6 nên góc cong nhẹ hơn note dán ngoài màn hình.
              </p>
              <p className="demo-muted">restLift = 0.6</p>
            </div>
          </DemoNote>
        </div>
      </section>

      <section className="demo-section">
        <h2>Khổ lớn (900 × 700)</h2>
        <div className="demo-row">
          <DemoNote
            noteId="019425a8-7c10-7000-8000-000000000030"
            color="ivory"
            width={900}
            height={700}
            forcedState={forcedState}
          >
            <div className="demo-note-inner">
              <h3 className="demo-title">900 × 700 — Kiểm tra vùng lọc và vân giấy</h3>
              <p className="demo-body">
                Tờ giấy khổ lớn để kiểm tra bóng đổ không bị cắt ở bất kỳ cạnh nào và vân giấy phủ
                đều trên toàn bề mặt.
              </p>
              <p className="demo-muted">900 × 700 px</p>
            </div>
          </DemoNote>
        </div>
      </section>
    </main>
  );
}

const rootElement = document.getElementById('root');
if (rootElement) {
  createRoot(rootElement).render(
    <StrictMode>
      <DemoApp />
    </StrictMode>,
  );
}
