// What is known about the selected module or function. Every repository
// string is rendered as React text.

import { ImpactList } from './ImpactList';
import { isModule, moduleOf } from './model';
import { Source } from './Source';
import { isTopLevel, whereabouts } from './whereabouts';
import type { GNode, Impact, Neighbor, ShowResult } from './types';

export interface Selected extends ShowResult {
  source: { text: string; first: number } | null;
}

/** Things `node` calls or is called by: those in the same module first, then the
 *  others, each with the name of its module. */
function Links({ title, of, node, onSelect }: { title: string; of: Neighbor[]; node: GNode; onSelect: (id: string) => void }) {
  const elsewhere = (n: Neighbor) => moduleOf(n.id) !== moduleOf(node.id);
  // Modules next to a module: nothing to tell apart.
  const tag = (n: Neighbor) => ((isModule(node) && isTopLevel(n)) || !(elsewhere(n) || isTopLevel(n)) ? null : <span className="elsewhere">{whereabouts(n)}</span>);
  const rows = [...of.filter((n) => !elsewhere(n)), ...of.filter(elsewhere)];
  return (
    <section data-testid={title.toLowerCase().replaceAll(' ', '-')}>
      <h3>
        {title} ({of.length})
      </h3>
      <ul>
        {rows.map((n) => (
          <li key={n.id}>
            <button type="button" className="button" data-node-id={n.id} title={n.id} onClick={() => onSelect(n.id)}>
              {n.name}
            </button>
            {tag(n)}
          </li>
        ))}
      </ul>
    </section>
  );
}

interface Props {
  d: Selected;
  /** The module on the map, or null for all of them. */
  openModule: string | null;
  /** Whether the module this is, or is in, is opened in place on the map. */
  inPlace: boolean;
  /** Whether this is on the map itself, not only its module. */
  onMap: boolean;
  /** Whether this is what is in focus. */
  focused: boolean;
  /** What the impact is shown of, if it is; not only for this. */
  impact: Impact | null;
  onSelect: (id: string) => void;
  onOpen: (module: string) => void;
  onPlace: (module: string, open: boolean) => void;
  onFocus: (id: string | null) => void;
  onImpact: (id: string | null) => void;
}

/** What can be done with a module or function on the map. */
function Actions({ d, openModule, inPlace, onMap, focused, impact, onOpen, onPlace, onFocus, onImpact }: Props) {
  const { node } = d;
  const module = moduleOf(node.id);
  const hasFunctions = !isModule(node) || Boolean(node.members);
  const canOpen = hasFunctions && openModule !== module && (isModule(node) || !onMap);
  const canPlace = hasFunctions && (isModule(node) || inPlace);
  const canFocus = focused || d.callers.length + d.callees.length > 0;
  const showsImpact = impact?.node.id === node.id;
  if (!hasFunctions && !canFocus) return null;
  return (
    <div className="actions">
      {canOpen && (
        <button type="button" className="button" onClick={() => onOpen(module)}>
          {isModule(node) ? 'Open' : 'Show on the map'}
        </button>
      )}
      {canPlace && (
        <button type="button" className="button" onClick={() => onPlace(module, !inPlace)}>
          {inPlace ? 'Close in place' : 'Open in place'}
        </button>
      )}
      {canFocus && (
        <button type="button" className="button" title="Fade everything but this, its callers and its callees" onClick={() => onFocus(focused ? null : node.id)}>
          {focused ? 'Stop focusing' : 'Focus'}
        </button>
      )}
      {hasFunctions && (
        <button type="button" className="button" title="Show everything that calls this, directly or through others" onClick={() => onImpact(showsImpact ? null : node.id)}>
          {showsImpact ? 'Stop showing impact' : 'Impact'}
        </button>
      )}
    </div>
  );
}

/** The right panel.
 *  Example: `<Details d={selected} openModule={null} inPlace={false} onMap focused={false} impact={null} onSelect={select} onOpen={open} onPlace={place} onFocus={focusOn} onImpact={impactOf} />`. */
export function Details(props: Props) {
  const { d, impact, onSelect } = props;
  const { node, source } = d;
  const file = node.loc?.file;
  // The path says a module's name and language too, unless it is a Go package of many files.
  const headedByFile = isModule(node) && node.lang !== 'go' && file !== undefined;
  return (
    <div data-testid="details" className={props.focused ? 'focused' : undefined}>
      <h2>{headedByFile ? file : node.name}</h2>
      {file && !headedByFile && (
        <p className="mono">
          {file}
          {!isModule(node) && `:${node.loc?.line}`}
        </p>
      )}
      <Actions {...props} />
      {impact && <ImpactList impact={impact} selected={node.id} onSelect={onSelect} />}
      {node.signature && <pre>{node.signature}</pre>}
      {node.doc && <p className="doc">{node.doc}</p>}
      {source && <Source key={node.id} text={source.text} first={source.first} lang={node.lang} />}
      <Links title="Callers" of={d.callers} node={node} onSelect={onSelect} />
      <Links title="Callees" of={d.callees} node={node} onSelect={onSelect} />
      {d.top_level_callees.length > 0 && <Links title="Called outside any function" of={d.top_level_callees} node={node} onSelect={onSelect} />}
    </div>
  );
}
