import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import App from '../App';
import { MarkdownEditor } from '../components/Viewers/MarkdownEditor';
import { setupTauriMock, MockBlobRecord } from './test-utils/tauriMock';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

function encodeUtf8Buffer(text: string): ArrayBuffer {
  const encoded = new TextEncoder().encode(text);
  return encoded.buffer.slice(encoded.byteOffset, encoded.byteOffset + encoded.byteLength);
}

describe('MarkdownEditor loading, debounced auto-save, and unmount cleanup', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('loads file bytes via readFileBytes, shows loading indicator, and decodes UTF-8 content', async () => {
    let resolveBytes!: (buf: ArrayBuffer) => void;
    const bytesPromise = new Promise<ArrayBuffer>((resolve) => {
      resolveBytes = resolve;
    });

    const { invokeMock } = setupTauriMock({
      handlers: {
        read_file_bytes: () => bytesPromise,
      },
    });

    render(<MarkdownEditor hash="abc123" fileName="notes.md" initialContent="" />);

    expect(screen.getByText('Loading...')).toBeInTheDocument();
    expect(invokeMock).toHaveBeenCalledWith('read_file_bytes', { hash: 'abc123' });

    await act(async () => {
      resolveBytes(encodeUtf8Buffer('# Loaded Heading\n\nBody text'));
    });

    await waitFor(() => {
      expect(screen.queryByText('Loading...')).not.toBeInTheDocument();
    });

    const textarea = screen.getByLabelText('Markdown note editor') as HTMLTextAreaElement;
    expect(textarea.value).toBe('# Loaded Heading\n\nBody text');
    expect(screen.getByText('Saved')).toBeInTheDocument();
  });

  it('recovers cleanly from readFileBytes errors and clears the loading state', async () => {
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    setupTauriMock({
      handlers: {
        read_file_bytes: () => Promise.reject(new Error('Blob unavailable offline')),
      },
    });

    render(<MarkdownEditor hash="missing-hash" fileName="notes.md" initialContent="# Fallback" />);

    await waitFor(() => {
      expect(screen.queryByText('Loading...')).not.toBeInTheDocument();
    });

    expect(errorSpy).toHaveBeenCalled();
    const textarea = screen.getByLabelText('Markdown note editor') as HTMLTextAreaElement;
    expect(textarea.value).toBe('# Fallback');
  });

  it('debounces onSave by 1000ms, resets on rapid edits, and transitions Unsaved -> Saving -> Saved', async () => {
    vi.useFakeTimers();

    let resolveSave!: () => void;
    const onSave = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          resolveSave = resolve;
        })
    );

    render(<MarkdownEditor initialContent="# Draft" onSave={onSave} />);
    const textarea = screen.getByLabelText('Markdown note editor');

    fireEvent.change(textarea, { target: { value: '# Draft 1' } });
    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();

    await act(async () => {
      vi.advanceTimersByTime(600);
    });
    expect(onSave).not.toHaveBeenCalled();

    // Second edit before 1000ms resets the debounce timer
    fireEvent.change(textarea, { target: { value: '# Draft 2' } });

    await act(async () => {
      vi.advanceTimersByTime(600);
    });
    expect(onSave).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(400);
    });
    expect(onSave).toHaveBeenCalledTimes(1);
    expect(onSave).toHaveBeenCalledWith('# Draft 2');
    expect(screen.getByText('Saving...')).toBeInTheDocument();

    await act(async () => {
      resolveSave();
    });
    expect(screen.getByText('Saved')).toBeInTheDocument();
  });

  it('keeps Unsaved changes indicator when debounced onSave rejects', async () => {
    vi.useFakeTimers();
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    const onSave = vi.fn().mockRejectedValue(new Error('Disk full'));

    render(<MarkdownEditor initialContent="# Initial" onSave={onSave} />);
    const textarea = screen.getByLabelText('Markdown note editor');

    fireEvent.change(textarea, { target: { value: '# Modified' } });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(onSave).toHaveBeenCalledWith('# Modified');
    expect(errorSpy).toHaveBeenCalled();
    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();
    expect(screen.queryByText('Saved')).not.toBeInTheDocument();
  });

  it('cancels pending debounce timer on unmount so stale onSave does not fire', async () => {
    vi.useFakeTimers();
    const onSave = vi.fn();

    const { unmount } = render(<MarkdownEditor initialContent="# Start" onSave={onSave} />);
    const textarea = screen.getByLabelText('Markdown note editor');

    fireEvent.change(textarea, { target: { value: '# Unmounted edit' } });
    unmount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });

    expect(onSave).not.toHaveBeenCalled();
  });
});

describe('App save_note integration and hash rebinding', () => {
  const NOTE_HASH_V1 = '1'.repeat(64);
  const NOTE_HASH_V2 = '2'.repeat(64);
  const NOTE_HASH_V3 = '3'.repeat(64);

  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('opens a markdown note, saves via save_note, rebinds markdownHash on hash change, and refreshes files', async () => {
    let currentFiles: MockBlobRecord[] = [
      {
        hash: NOTE_HASH_V1,
        name: 'lecture-notes.md',
        size_bytes: 128,
        last_accessed_at: 1700000000,
        is_pinned: false,
        owner_node_id: 'a'.repeat(64),
        is_cached: true,
        is_quarantined: false,
      },
    ];

    const savedContents: Record<string, string> = {
      [NOTE_HASH_V1]: '# Week 1 Notes',
    };

    const { invokeMock } = setupTauriMock({
      handlers: {
        list_files: () => currentFiles,
        read_file_bytes: (args) => {
          const hash = String(args?.hash ?? '');
          return encodeUtf8Buffer(savedContents[hash] ?? '');
        },
        save_note: (args) => {
          const hash = String(args?.hash ?? '');
          const content = String(args?.content ?? '');
          const nextHash = hash === NOTE_HASH_V1 ? NOTE_HASH_V2 : NOTE_HASH_V3;
          savedContents[nextHash] = content;
          currentFiles = [{ ...currentFiles[0], hash: nextHash }];
          return nextHash;
        },
      },
    });

    render(<App />);

    // Open the markdown file from the explorer
    const fileButton = await screen.findByRole('button', { name: 'lecture-notes.md' });
    fireEvent.click(fileButton);

    const textarea = (await screen.findByLabelText('Markdown note editor')) as HTMLTextAreaElement;
    await waitFor(() => {
      expect(textarea.value).toBe('# Week 1 Notes');
    });

    // Enable fake timers only after the lazy editor has mounted and loaded
    vi.useFakeTimers();

    const listFilesCallsBefore = invokeMock.mock.calls.filter(([cmd]) => cmd === 'list_files').length;

    fireEvent.change(textarea, { target: { value: '# Week 1 Notes - Updated' } });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(invokeMock).toHaveBeenCalledWith('save_note', {
      hash: NOTE_HASH_V1,
      name: 'lecture-notes.md',
      content: '# Week 1 Notes - Updated',
    });

    const listFilesCallsAfter = invokeMock.mock.calls.filter(([cmd]) => cmd === 'list_files').length;
    expect(listFilesCallsAfter).toBeGreaterThan(listFilesCallsBefore);

    // Edit again and verify App rebound markdownHash to NOTE_HASH_V2
    fireEvent.change(textarea, { target: { value: '# Week 1 Notes - Second Revision' } });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(invokeMock).toHaveBeenCalledWith('save_note', {
      hash: NOTE_HASH_V2,
      name: 'lecture-notes.md',
      content: '# Week 1 Notes - Second Revision',
    });
  });
});
