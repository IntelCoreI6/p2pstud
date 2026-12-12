import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import { MarkdownEditor } from '../components/Viewers/MarkdownEditor';

describe('MarkdownEditor Security (AUDIT-14)', () => {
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
});
