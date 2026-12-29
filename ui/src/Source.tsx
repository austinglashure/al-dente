// Source code with syntax highlighting. The highlighter gives a tree, not
// HTML, and every piece of repository text in it is rendered as React text.

import bash from 'highlight.js/lib/languages/bash';
import clojure from 'highlight.js/lib/languages/clojure';
import go from 'highlight.js/lib/languages/go';
import java from 'highlight.js/lib/languages/java';
import javascript from 'highlight.js/lib/languages/javascript';
import php from 'highlight.js/lib/languages/php';
import python from 'highlight.js/lib/languages/python';
import ruby from 'highlight.js/lib/languages/ruby';
import rust from 'highlight.js/lib/languages/rust';
import typescript from 'highlight.js/lib/languages/typescript';
import xml from 'highlight.js/lib/languages/xml';
import { createLowlight } from 'lowlight';
import { useMemo, type ReactNode } from 'react';

/** By Leña's names for the languages it reads; `xml` is for JSX. */
const lowlight = createLowlight({ bash, clojure, go, java, javascript, php, python, ruby, rust, typescript, xml });

/** Longer text is shown without colours, which would take too long. */
const MAX_COLOURED = 300_000;

type Tree = ReturnType<typeof lowlight.highlight>;

function coloured(nodes: Tree['children']): ReactNode[] {
  return nodes.map((n, i) => {
    if (n.type === 'text') return n.value;
    if (n.type !== 'element') return null;
    const names = n.properties.className;
    return (
      <span key={i} className={Array.isArray(names) ? names.join(' ') : undefined}>
        {coloured(n.children)}
      </span>
    );
  });
}

/** Source text with line numbers, `first` being the first line's.
 *  Example: `<Source text={'fn main() {}\n'} first={12} lang="rust" />`. */
export function Source({ text, first, lang }: { text: string; first: number; lang: string }) {
  const code = text.replace(/\n$/, '');
  const pieces = useMemo(() => (lowlight.registered(lang) && code.length <= MAX_COLOURED ? coloured(lowlight.highlight(lang, code).children) : code), [code, lang]);
  const numbers = code.split('\n').map((_, i) => first + i);
  return (
    <pre className="source" data-testid="source">
      <span className="ln">{numbers.join('\n')}</span>
      <code>{pieces}</code>
    </pre>
  );
}
