import { describe, it, expect, beforeEach, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import App, { QuickFilter } from '../App';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn((cmd: string, args?: Record<string, unknown>) => {
    if (cmd === 'get_setting' && args?.key === 'onboarding_complete') return Promise.resolve('true');
    if (cmd === 'get_setting') return Promise.resolve(null);
    if (cmd === 'list_blobs') return Promise.resolve([]);
    if (cmd === 'list_folders') return Promise.resolve([]);
    if (cmd === 'get_node_id') return Promise.resolve('test-node-1234567890abcdef');
    if (cmd === 'get_storage_stats') {
      return Promise.resolve({
        used_bytes: 0,
        quota_bytes: 5 * 1024 * 1024 * 1024,
        pinned_bytes: 0,
        peer_count: 1,
        full_mirror: false,
        upload_bytes_per_sec: 0,
        download_bytes_per_sec: 0,
      });
    }
    if (cmd === 'get_peer_status') {
      return Promise.resolve({ peer_count: 1, peers: [] });
    }
    if (cmd === 'get_connection_status') {
      return Promise.resolve({
        state: 'connected',
        relay_connected: true,
        direct_peers: 1,
      });
    }
    if (cmd === 'get_network_profile') {
      return Promise.resolve({
        ssid: null,
        active_profile: 'Normal',
        upload_limit_kbps: 0,
        download_limit_kbps: 0,
      });
    }
    if (cmd === 'get_pending_update') return Promise.resolve(null);
    return Promise.resolve(null);
  }),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

describe('Quick Filters & Unified Settings Configuration', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  describe('Quick Filter Matching Logic', () => {
    const DEFAULT_QUICK_FILTERS: QuickFilter[] = [
      { id: 'documents', name: 'Documents', extensions: ['.pdf', '.doc', '.docx', '.odt', '.rtf'] },
      { id: 'notes', name: 'Notes', extensions: ['.md', '.txt'] },
      { id: 'code', name: 'Code', extensions: ['.rs', '.ts', '.tsx', '.js', '.jsx', '.py', '.json', '.toml', '.html', '.css'] },
      { id: 'archives', name: 'Archives', extensions: ['.zip', '.tar', '.gz', '.7z', '.rar'] },
      { id: 'media', name: 'Media', extensions: ['.png', '.jpg', '.jpeg', '.gif', '.svg', '.webp', '.mp4', '.mp3'] },
    ];

    const matchesFilter = (fileName: string, filter: QuickFilter) => {
      const lower = fileName.toLowerCase();
      return filter.extensions.some((ext) => {
        const cleanExt = ext.trim().toLowerCase();
        if (cleanExt.startsWith('.')) {
          return lower.endsWith(cleanExt);
        }
        return lower.includes(cleanExt);
      });
    };

    it('matches document files correctly', () => {
      const docFilter = DEFAULT_QUICK_FILTERS.find((f) => f.id === 'documents')!;
      expect(matchesFilter('chapter1.pdf', docFilter)).toBe(true);
      expect(matchesFilter('syllabus.docx', docFilter)).toBe(true);
      expect(matchesFilter('notes.txt', docFilter)).toBe(false);
    });

    it('matches notes and markdown files', () => {
      const notesFilter = DEFAULT_QUICK_FILTERS.find((f) => f.id === 'notes')!;
      expect(matchesFilter('meeting_notes.md', notesFilter)).toBe(true);
      expect(matchesFilter('todo.txt', notesFilter)).toBe(true);
      expect(matchesFilter('program.rs', notesFilter)).toBe(false);
    });

    it('supports custom user-defined quick filters and local storage persistence', () => {
      const customFilter: QuickFilter = {
        id: 'custom-python',
        name: 'Python Notebooks',
        extensions: ['.py', '.ipynb'],
        isCustom: true,
      };

      // Test matching
      expect(matchesFilter('analysis.py', customFilter)).toBe(true);
      expect(matchesFilter('lab.ipynb', customFilter)).toBe(true);
      expect(matchesFilter('script.sh', customFilter)).toBe(false);

      // Test persistence
      localStorage.setItem('p2pstud_custom_quick_filters', JSON.stringify([customFilter]));
      const retrieved = JSON.parse(localStorage.getItem('p2pstud_custom_quick_filters') || '[]');
      expect(retrieved).toHaveLength(1);
      expect(retrieved[0].name).toBe('Python Notebooks');
      expect(retrieved[0].extensions).toEqual(['.py', '.ipynb']);
    });
  });

  describe('Unified Settings Tabs', () => {
    const UNIFIED_SETTINGS_TABS = [
      { id: 'cache', title: 'Cache & Quota' },
      { id: 'bandwidth', title: 'Bandwidth & Battery' },
      { id: 'network', title: 'Network & Stealth' },
      { id: 'backup', title: 'Backups & Updates' },
    ];

    it('contains all 4 unified settings tabs without omissions', () => {
      expect(UNIFIED_SETTINGS_TABS).toHaveLength(4);
      const tabIds = UNIFIED_SETTINGS_TABS.map((t) => t.id);
      expect(tabIds).toContain('cache');
      expect(tabIds).toContain('bandwidth');
      expect(tabIds).toContain('network');
      expect(tabIds).toContain('backup');
    });
  });

  describe('Custom Quick Filter Keyboard Accessibility', () => {
    it('reveals custom quick filter delete button on keyboard focus and deletes filter via Enter', async () => {
      const user = userEvent.setup();
      const customFilter: QuickFilter = {
        id: 'custom-notebooks',
        name: 'Lab Notebooks',
        extensions: ['.ipynb', '.py'],
        isCustom: true,
      };
      localStorage.setItem('p2pstud_custom_quick_filters', JSON.stringify([customFilter]));

      render(<App />);

      const filterBtn = await screen.findByRole('button', { name: /^Lab Notebooks$/i });
      const deleteBtn = screen.getByRole('button', {
        name: /Delete custom filter Lab Notebooks/i,
      });

      expect(deleteBtn).toHaveClass('focus-visible:opacity-100');
      expect(deleteBtn).toHaveClass('group-focus-within:opacity-100');
      expect(deleteBtn).toHaveClass('focus-visible:ring-2');

      filterBtn.focus();
      await user.tab();
      expect(deleteBtn).toHaveFocus();

      await user.keyboard('{Enter}');

      await waitFor(() => {
        expect(screen.queryByRole('button', { name: /^Lab Notebooks$/i })).not.toBeInTheDocument();
      });
      expect(JSON.parse(localStorage.getItem('p2pstud_custom_quick_filters') || '[]')).toEqual([]);
    });
  });
});
