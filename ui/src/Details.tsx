// What is known about the selected module or function. Every repository
// string is rendered as React text.

import { isModule } from './model';
import type { Neighbor, ShowResult } from './types';

export interface Selected extends ShowResult {
  source: { text: string; first: number } | null;
}

function Links({ title, of, onSelect }: { title: string; of: Neighbor[]; onSelect: (id: string) => void }) {
  return (
    <section data-testid={title.toLowerCase()}>
      <h3>
        {title} ({of.length})
      </h3>
      <ul>
        {of.map((n) => (
          <li key={n.id}>
            <button type="button" className="button" data-node-id={n.id} title={n.id} onClick={() => onSelect(n.id)}>
              {n.name}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The right panel.
 *  Example: `<Details d={selected} onSelect={select} onOpen={open} />`. */
export function Details({ d, onSelect, onOpen }: { d: Selected; onSelect: (id: string) => void; onOpen: (id: string) => void }) {
  const { node, source } = d;
  return (
    <div data-testid="details">
      <h2>{node.name}</h2>
      <p className="muted">
        {node.lang}
        {node.module && ` · ${node.module}`}
      </p>
      {node.loc && (
        <p className="mono">
          {node.loc.file}
          {!isModule(node) && `:${node.loc.line}`}
        </p>
      )}
      {isModule(node) && (
        <button type="button" className="button" onClick={() => onOpen(node.id)}>
          Show its functions
        </button>
      )}
      {node.signature && <pre>{node.signature}</pre>}
      {node.doc && <p className="doc">{node.doc}</p>}
      <Links title="Callers" of={d.callers} onSelect={onSelect} />
      <Links title="Callees" of={d.callees} onSelect={onSelect} />
      {source && (
        <section>
          <h3>Source</h3>
          <pre data-testid="source">
            {source.text
              .replace(/\n$/, '')
              .split('\n')
              .map((line, i) => (
                <div key={i}>
                  <span className="ln">{source.first + i}</span>
                  {line}
                </div>
              ))}
          </pre>
        </section>
      )}
    </div>
  );
}
