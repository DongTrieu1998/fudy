import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test, vi } from 'vitest';

import { appVersion } from '../../api/app';
import { AboutWindow } from './AboutWindow';

vi.mock('../../api/app');

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test('shows the version of the running app', async () => {
  vi.mocked(appVersion).mockResolvedValue('1.2.3');
  render(<AboutWindow />);
  expect(await screen.findByText('Phiên bản 1.2.3')).toBeTruthy();
});

test('says so when the version cannot be read', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  vi.mocked(appVersion).mockRejectedValue(new Error('no version'));
  render(<AboutWindow />);
  expect((await screen.findByRole('alert')).textContent).toContain('Không đọc được');
});
