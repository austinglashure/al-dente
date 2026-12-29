// What is known about the selected module or function. Every repository
// string is rendered as React text.

import { isModule, moduleOf } from './model';
import { Source } from './Source';
import type { Neighbor, ShowResult } from './types';

export interface Selected extends ShowResult {
  source: { text: string; first: number } | null;
}

/** Callers or callees of a node in `module`: those in the same module first,
 *  then the others, each with the name of its module. */
function Links({ title, of, module, onSelect }: { title: string; of: Neighbor[]; module: string; onSelect: (id: string) => void }) {
  const elsewhere = (n: Neighbor) => moduleOf(n.id) !== n.id && moduleOf(n.id) !== module;
  const rows = [...of.filter((n) => !elsewhere(n)), ...of.filter(elsewhere)];
  return (
    <section data-testid={title.toLowerCase()}>
      <h3>
        {title} ({of.length})
      </h3>
      <ul>
        {rows.map((n) => (
          <li key={n.id}>
            <button type="button" className="button" data-node-id={n.id} title={n.id} onClick={() => onSelect(n.id)}>
              {n.name}
            </button>
            {elsewhere(n) && <span className="elsewhere">{moduleOf(n.id).slice(n.id.indexOf(':') + 1)}</span>}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The right panel.
 *  Example: `<Details d={selected} openModule={null} onSelect={select} onOpen={open} />`. */
export function Details({ d, openModule, onSelect, onOpen }: { d: Selected; /** The module on the map, or null for all of them. */ openModule: string | null; onSelect: (id: string) => void; onOpen: (id: string) => void }) {
  const { node, source } = d;
  const file = node.loc?.file;
  // The path says a module's name and language too, unless it is a Go package of many files.
  const headedByFile = isModule(node) && node.lang !== 'go' && file !== undefined;
  return (
    <div data-testid="details">
      <h2>{headedByFile ? file : node.name}</h2>
      {file && !headedByFile && (
        <p className="mono">
          {file}
          {!isModule(node) && `:${node.loc?.line}`}
        </p>
      )}
      {openModule !== moduleOf(node.id) && (
        <button type="button" className="button" onClick={() => onOpen(moduleOf(node.id))}>
          {isModule(node) ? 'Show its functions' : 'Show on the map'}
        </button>
      )}
      {node.signature && <pre>{node.signature}</pre>}
      {node.doc && <p className="doc">{node.doc}</p>}
      {source && <Source key={node.id} text={source.text} first={source.first} lang={node.lang} />}
      <Links title="Callers" of={d.callers} module={moduleOf(node.id)} onSelect={onSelect} />
      <Links title="Callees" of={d.callees} module={moduleOf(node.id)} onSelect={onSelect} />
    </div>
  );
}
