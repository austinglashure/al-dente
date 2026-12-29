import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { Source } from './Source';

afterEach(cleanup);
const code = () => screen.getByTestId('source').querySelector('code');

test('every language Leña reads is coloured, and the text stays the same', () => {
  const samples: Record<string, string> = {
    bash: 'if true; then echo "a"; fi',
    clojure: '(defn total [xs] (reduce + 0 xs))',
    go: 'func main() { return }',
    java: 'public class Shop { }',
    javascript: 'const a = () => "b";',
    php: 'function total($a) { return 1; }',
    python: 'def checkout(cart):\n    return "x"',
    ruby: 'def total\n  1\nend',
    rust: 'fn main() { let a = 1; }',
    typescript: 'export function f(a: string): number { return 1; }',
  };
  for (const [lang, text] of Object.entries(samples)) {
    render(<Source text={text} first={1} lang={lang} />);
    expect(code()?.textContent, lang).toBe(text);
    expect(code()?.querySelectorAll('span[class^="hljs-"]').length, lang).toBeGreaterThan(0);
    cleanup();
  }
});

test('lines are numbered from where the text starts', () => {
  render(<Source text={'a\nb\n'} first={9} lang="python" />);
  expect(screen.getByTestId('source').querySelector('.ln')?.textContent).toBe('9\n10');
});

test('markup in the source is text, and an unknown language is shown plain', () => {
  const text = '"<img src=x onerror=alert(1)>" </code><script>alert(1)</script>';
  for (const lang of ['javascript', 'cobol']) {
    render(<Source text={text} first={1} lang={lang} />);
    expect(code()?.textContent).toBe(text);
    expect(document.querySelector('img, script')).toBeNull();
    cleanup();
  }
});
