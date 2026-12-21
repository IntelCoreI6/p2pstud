import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, waitFor, act } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createTauriIpcHarness, type TauriIpcHarness } from './helpers/tauriIpcHarness';
import type { StorageStats } from '../types';

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

import { BandwidthSettings } from '../components/Settings/BandwidthSettings';

describe('BandwidthSettings workflows', () => {
  let harness: TauriIpcHarness;

  beforeEach(() => {
    harness = createTauriIpcHarness({
      settings: {
        bandwidth_cap: '1mb',
        battery_mode: 'eco',
        warn_metered: false,
      },
    });
    harness.bind(invokeMock);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('loads initial bandwidth, battery mode, and metered settings from get_app_settings', async () => {
    render(<BandwidthSettings />);

    await waitFor(() => {
      expect((screen.getByRole('combobox') as HTMLSelectElement).value).toBe('1mb');
    });

    expect(screen.getByDisplayValue('eco')).toBeChecked();
    expect(screen.getByLabelText(/Warn on Mobile Hotspots/i)).not.toBeChecked();
  });

  it('defaults battery_mode to pause when battery_mode is absent', async () => {
    harness = createTauriIpcHarness({
      settings: {
        bandwidth_cap: '128kb',
        battery_mode: undefined,
        warn_metered: true,
      },
    });
    harness.bind(invokeMock);

    render(<BandwidthSettings />);

    await waitFor(() => {
      expect(screen.getByDisplayValue('pause')).toBeChecked();
      expect((screen.getByRole('combobox') as HTMLSelectElement).value).toBe('128kb');
    });
  });

  it('formats live upload and download speeds across zero, KB/s, and MB/s ranges', async () => {
    const stats: StorageStats = {
      used_bytes: 1024,
      quota_bytes: 1024 * 1024,
      pinned_bytes: 0,
      peer_count: 3,
      full_mirror: false,
      upload_bytes_per_sec: 512 * 1024, // 512.0 KB/s
      download_bytes_per_sec: 2.5 * 1024 * 1024, // 2.50 MB/s
    };

    const { rerender } = render(<BandwidthSettings stats={stats} />);

    expect(screen.getByText('512.0 KB/s')).toBeInTheDocument();
    expect(screen.getByText('2.50 MB/s')).toBeInTheDocument();

    rerender(
      <BandwidthSettings
        stats={{
          ...stats,
          upload_bytes_per_sec: 0,
          download_bytes_per_sec: 0,
        }}
      />
    );

    expect(screen.getAllByText('0.0 KB/s')).toHaveLength(2);

    await waitFor(() => {
      expect(harness.getCalls('get_app_settings')).toHaveLength(1);
    });
  });

  it('auto-saves bandwidth_cap, battery_mode, and warn_metered without a submit button and clears Saved pill after timeout', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

    render(<BandwidthSettings />);

    await waitFor(() => {
      expect((screen.getByRole('combobox') as HTMLSelectElement).value).toBe('1mb');
    });

    expect(screen.queryByRole('button', { name: /Save Bandwidth & Battery Settings/i })).not.toBeInTheDocument();

    await user.selectOptions(screen.getByRole('combobox'), '2mb');
    await waitFor(() => {
      expect(harness.state.settings.bandwidth_cap).toBe('2mb');
      expect(screen.getByText(/^Saved$/i)).toBeInTheDocument();
    });

    await user.click(screen.getByDisplayValue('normal'));
    await waitFor(() => {
      expect(harness.state.settings.battery_mode).toBe('normal');
    });

    await user.click(screen.getByLabelText(/Warn on Mobile Hotspots/i));
    await waitFor(() => {
      expect(harness.state.settings.warn_metered).toBe(true);
      expect(screen.getByText(/^Saved$/i)).toBeInTheDocument();
    });

    act(() => {
      vi.advanceTimersByTime(3000);
    });

    expect(screen.queryByText(/^Saved$/i)).not.toBeInTheDocument();
  });

  it('shows inline error alert and rolls back local state when auto-saving battery mode fails', async () => {
    const user = userEvent.setup();

    harness.failNext('set_battery_mode', 'Battery daemon unavailable');

    render(<BandwidthSettings />);

    await waitFor(() => {
      expect(screen.getByDisplayValue('eco')).toBeChecked();
    });

    await user.click(screen.getByDisplayValue('normal'));

    await waitFor(() => {
      const alert = screen.getByRole('alert');
      expect(alert).toHaveTextContent(/Battery daemon unavailable/i);
    });

    // Local selection rolled back to previous committed value ('eco')
    expect(screen.getByDisplayValue('eco')).toBeChecked();
    expect(screen.getByDisplayValue('normal')).not.toBeChecked();
  });

  it('binds throughput status badge truthfully to stats (Live Monitoring, Seeking Peers, Offline)', async () => {
    const baseStats: StorageStats = {
      used_bytes: 1024,
      quota_bytes: 1024 * 1024,
      pinned_bytes: 0,
      peer_count: 0,
      full_mirror: false,
      upload_bytes_per_sec: 0,
      download_bytes_per_sec: 0,
      is_online: false,
      relay_connected: false,
    };

    const { rerender } = render(<BandwidthSettings stats={null} />);
    expect(screen.getByText('Offline')).toBeInTheDocument();

    rerender(<BandwidthSettings stats={{ ...baseStats, is_online: true, peer_count: 0, relay_connected: false }} />);
    expect(screen.getByText('Seeking Peers')).toBeInTheDocument();

    rerender(<BandwidthSettings stats={{ ...baseStats, is_online: true, peer_count: 2, relay_connected: false }} />);
    expect(screen.getByText('Live Monitoring')).toBeInTheDocument();

    rerender(<BandwidthSettings stats={{ ...baseStats, is_online: true, peer_count: 0, relay_connected: true }} />);
    expect(screen.getByText('Live Monitoring')).toBeInTheDocument();

    await waitFor(() => {
      expect(harness.getCalls('get_app_settings')).toHaveLength(1);
    });
  });
});
