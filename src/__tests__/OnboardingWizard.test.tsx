import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { OnboardingWizard } from '../components/Onboarding/OnboardingWizard';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

describe('OnboardingWizard battery_mode migration', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(invoke).mockResolvedValue(undefined);
  });

  it('saves battery_mode as pause in Quick Setup via update_app_settings', async () => {
    const onComplete = vi.fn();
    render(<OnboardingWizard onComplete={onComplete} />);

    fireEvent.click(screen.getByRole('button', { name: /Quick Setup/i }));
    fireEvent.click(screen.getByRole('button', { name: /Continue/i }));
    fireEvent.click(screen.getByRole('button', { name: /Complete Setup/i }));

    await waitFor(() => {
      expect(onComplete).toHaveBeenCalledTimes(1);
    });

    expect(invoke).not.toHaveBeenCalledWith('set_battery_mode', expect.anything());
    expect(invoke).toHaveBeenCalledWith('update_app_settings', {
      settings: {
        relay_url: 'https://euc1-1.relay.n0.iroh.link/',
        cache_limit_bytes: 5368709120,
        full_mirror: false,
        network_secret: '',
        onboarding_complete: 'true',
        bandwidth_cap: '512kb',
        battery_mode: 'pause',
        warn_metered: true,
      },
    });
  });

  it('calls set_battery_mode and update_app_settings with pause when Advanced Setup checkbox is checked', async () => {
    const onComplete = vi.fn();
    render(<OnboardingWizard onComplete={onComplete} />);

    fireEvent.click(screen.getByRole('button', { name: /Custom \/ Advanced Setup/i }));
    // Step 1: Credentials
    fireEvent.click(screen.getByRole('button', { name: /Continue/i }));
    // Step 2: Storage Quota
    fireEvent.click(screen.getByRole('button', { name: /Next/i }));
    // Step 3: Network Profile
    fireEvent.click(screen.getByRole('button', { name: /Next/i }));
    // Step 4: Bandwidth & Battery Defense (checkbox is checked by default)
    const checkbox = screen.getByLabelText(/Pause background seeding when running on battery/i);
    expect(checkbox).toBeChecked();
    fireEvent.click(screen.getByRole('button', { name: /Next/i }));
    // Step 5: Relay Server
    fireEvent.click(screen.getByRole('button', { name: /Complete Setup/i }));

    await waitFor(() => {
      expect(onComplete).toHaveBeenCalledTimes(1);
    });

    expect(invoke).toHaveBeenCalledWith('set_battery_mode', { mode: 'pause' });
    expect(invoke).toHaveBeenCalledWith('update_app_settings', {
      settings: {
        relay_url: 'https://euc1-1.relay.n0.iroh.link/',
        cache_limit_bytes: 5368709120,
        full_mirror: false,
        network_secret: '',
        onboarding_complete: 'true',
        bandwidth_cap: '512kb',
        battery_mode: 'pause',
        warn_metered: true,
      },
    });
  });

  it('calls set_battery_mode and update_app_settings with normal when Advanced Setup checkbox is unchecked', async () => {
    const onComplete = vi.fn();
    render(<OnboardingWizard onComplete={onComplete} />);

    fireEvent.click(screen.getByRole('button', { name: /Custom \/ Advanced Setup/i }));
    fireEvent.click(screen.getByRole('button', { name: /Continue/i }));
    fireEvent.click(screen.getByRole('button', { name: /Next/i }));
    fireEvent.click(screen.getByRole('button', { name: /Next/i }));

    const checkbox = screen.getByLabelText(/Pause background seeding when running on battery/i);
    fireEvent.click(checkbox);
    expect(checkbox).not.toBeChecked();

    fireEvent.click(screen.getByRole('button', { name: /Next/i }));
    fireEvent.click(screen.getByRole('button', { name: /Complete Setup/i }));

    await waitFor(() => {
      expect(onComplete).toHaveBeenCalledTimes(1);
    });

    expect(invoke).toHaveBeenCalledWith('set_battery_mode', { mode: 'normal' });
    expect(invoke).toHaveBeenCalledWith('update_app_settings', {
      settings: {
        relay_url: 'https://euc1-1.relay.n0.iroh.link/',
        cache_limit_bytes: 5368709120,
        full_mirror: false,
        network_secret: '',
        onboarding_complete: 'true',
        bandwidth_cap: '512kb',
        battery_mode: 'normal',
        warn_metered: true,
      },
    });
  });
});
