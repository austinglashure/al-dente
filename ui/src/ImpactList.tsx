// What a change could affect, as a list, and why. Every repository string is
// rendered as React text.

import { moduleOf } from './model';
import type { Affected, Impact, Neighbor } from './types';
import { isTopLevel, whereabouts } from './whereabouts';

/** The calls that lead from something affected to the change, both included;
 *  empty if it is not affected.
 *  Example: `chainTo(impact, 'go:main/openPlace')` is `openPlace`, `getPlace`, `request`. */
export function chainTo(impact: Impact, id: string): Neighbor[] {
  const by = new Map(impact.affected.map((a) => [a.id, a]));
  const chain: Neighbor[] = [];
  let at = by.get(id);
  let end = id;
  while (at) {
    chain.push(at);
    end = at.via;
    at = by.get(at.via);
  }
  // For a module, the chain ends at the one of its functions that is called.
  return chain.length > 0 ? [...chain, { id: end, name: end.slice(end.indexOf('/') + 1) }] : [];
}

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;
const away = (steps: number) => (steps === 1 ? 'Calls it directly' : `${steps} steps away`);

/** Functions to go to, each with its module, and modules for their code outside any. */
function Rows({ of, onSelect }: { of: Neighbor[]; onSelect: (id: string) => void }) {
  return of.map((n) => (
    <li key={n.id}>
      <button type="button" className="button" data-node-id={n.id} title={n.id} onClick={() => onSelect(n.id)}>
        {n.name}
      </button>
      <span className="elsewhere">{whereabouts(n)}</span>
    </li>
  ));
}

/** All that is affected, the nearest first. */
function ByDistance({ of, onSelect }: { of: Affected[]; onSelect: (id: string) => void }) {
  const steps = [...new Set(of.map((a) => a.steps))].sort((a, b) => a - b);
  return steps.map((s) => {
    const rows = of.filter((a) => a.steps === s);
    return (
      <section key={s} className={`step step-${Math.min(s, 4)}`}>
        <h3>
          {away(s)} ({rows.length})
        </h3>
        <ul>
          <Rows of={rows} onSelect={onSelect} />
        </ul>
      </section>
    );
  });
}

interface Props {
  impact: Impact;
  selected: string | null;
  onSelect: (id: string) => void;
}

/** How much is affected in all. */
function total({ node, definitions, top_level, modules }: Impact): string {
  const functions = count(definitions, 'function');
  const code = `ode outside any function in ${count(top_level, 'module')}`;
  const change = `could be affected by a change to ${node.name}`;
  if (top_level === 0) return `${functions} in ${count(modules, 'module')} ${change}.`;
  if (definitions === 0) return `C${code} ${change}.`;
  return `${functions}, and c${code}, ${change}${modules > 1 ? `, across ${modules} modules` : ''}.`;
}

/** What a change could affect; or, for something else that is selected, how
 *  the change could reach it.
 *  Example: `<ImpactList impact={impact} selected="go:main/openPlace" onSelect={select} />`. */
export function ImpactList({ impact, selected, onSelect }: Props) {
  const { node, affected, truncated } = impact;
  const body = () => {
    if (selected === null || selected === node.id) {
      if (affected.length === 0) return <p>No callers recorded.</p>;
      return (
        <>
          <p>
            {total(impact)}
            {truncated && ` The nearest ${affected.length} are listed.`}
          </p>
          <ByDistance of={affected} onSelect={onSelect} />
        </>
      );
    }
    const self = affected.find((a) => a.id === selected);
    const inside = affected.filter((a) => a !== self && moduleOf(a.id) === selected);
    if (!self && inside.length === 0) return <p>{moduleOf(selected) === node.id ? `This is part of ${node.name}.` : `No recorded calls lead from here to ${node.name}.`}</p>;
    return (
      <>
        {self && (
          <>
            <p>
              {isTopLevel(self) ? 'Its code outside any function could' : 'Could'} be affected by a change to {node.name}, {self.steps === 1 ? 'which it calls' : `${self.steps} steps away`}:
            </p>
            <ul className="chain">
              <Rows of={chainTo(impact, selected)} onSelect={onSelect} />
            </ul>
          </>
        )}
        {inside.length > 0 && (
          <>
            <p>
              {count(inside.length, 'function')} here could be affected by a change to {node.name}.
            </p>
            <ByDistance of={inside} onSelect={onSelect} />
          </>
        )}
      </>
    );
  };
  return (
    <div className="impact" data-testid="impact">
      {body()}
      <p className="muted">Based on the calls Leña recorded: some may be missing, and some may be matched to the wrong function.</p>
    </div>
  );
}
