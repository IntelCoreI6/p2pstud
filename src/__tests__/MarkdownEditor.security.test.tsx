import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import { MarkdownEditor } from '../components/Viewers/MarkdownEditor';
import { isDangerousFile } from '../components/Explorer/FileRow';

describe('MarkdownEditor Security (AUDIT-14, AUDIT-49, AUDIT-57)', () => {
  it('strips Tailwind class attributes from peer-shared markdown HTML', () => {
    const maliciousMd = '<p class="fixed inset-0 z-50 bg-red-500">Phishing Overlay</p>';
    const { container } = render(<MarkdownEditor initialContent={maliciousMd} />);
    const overlay = container.querySelector('.fixed.inset-0.z-50');
    expect(overlay).toBeNull();
    expect(container.textContent).toContain('Phishing Overlay');
  });

  it('intercepts anchor clicks in markdown preview to prevent WebView navigation', () => {
    const md = '[Click here](https://evil.example/phish)';
    const { container } = render(<MarkdownEditor initialContent={md} />);
    const link = container.querySelector('a[href="https://evil.example/phish"]');
    expect(link).not.toBeNull();

    const clickEvent = new MouseEvent('click', { bubbles: true, cancelable: true });
    const dispatched = link!.dispatchEvent(clickEvent);
    expect(dispatched).toBe(false);
    expect(clickEvent.defaultPrevented).toBe(true);
  });

  it('renders .txt files inside <pre> without interpreting HTML or markdown', () => {
    const txtPayload = '<a href="https://evil.example">Raw Link</a>\n# Not a Heading';
    const { container } = render(
      <MarkdownEditor fileName="notes.txt" initialContent={txtPayload} />
    );
    expect(container.querySelector('pre')).not.toBeNull();
    expect(container.querySelector('a[href="https://evil.example"]')).toBeNull();
    expect(container.querySelector('h1')).toBeNull();
    expect(container.querySelector('pre')!.textContent).toContain('# Not a Heading');
  });

  it('intercepts middle-click (auxclick) and contextmenu on markdown links (AUDIT-49)', () => {
    const md = '[Middle Click](https://evil.example/aux)';
    const { container } = render(<MarkdownEditor initialContent={md} />);
    const link = container.querySelector('a[href="https://evil.example/aux"]');
    expect(link).not.toBeNull();

    const auxEvent = new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 });
    link!.dispatchEvent(auxEvent);
    expect(auxEvent.defaultPrevented).toBe(true);

    const ctxEvent = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    link!.dispatchEvent(ctxEvent);
    expect(ctxEvent.defaultPrevented).toBe(true);
  });

  it('flags expanded dangerous executable, archive, shortcut, and macro extensions (AUDIT-57)', () => {
    for (const risky of [
      'invoice.lnk', 'portal.url', 'runner.hta', 'tool.jar', 'disk.iso',
      'installer.dmg', 'app.appimage', 'legacy.doc', 'macro.xlsm', 'script.ps1',
    ]) {
      expect(isDangerousFile(risky)).toBe(true);
    }
    for (const safe of ['lecture.pdf', 'notes.md', 'slides.pptx', 'diagram.png']) {
      expect(isDangerousFile(safe)).toBe(false);
    }
  });
});
